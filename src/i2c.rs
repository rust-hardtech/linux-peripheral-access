// Modified for Linux Peripheral Access: query I2C adapter capabilities.
//! Implementation of [`embedded-hal`] I2C traits
//!
//! [`embedded-hal`]: https://docs.rs/embedded-hal

use std::fmt;
use std::fs::File;
use std::io;
use std::ops;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use embedded_hal::i2c::NoAcknowledgeSource;
use i2cdev::core::I2CDevice;
use i2cdev::linux::LinuxI2CError;
use nix::libc;

const I2C_FUNCS: libc::c_uint = 0x0705;
const I2C_FUNC_I2C: libc::c_ulong = 0x0000_0001;
const I2C_FUNC_SMBUS_BYTE_DATA: libc::c_ulong = 0x0018_0000;

/// Functionality reported by a Linux I2C or SMBus adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct I2cAdapterCapabilities(libc::c_ulong);

impl I2cAdapterCapabilities {
    /// Query a `/dev/i2c-*` adapter using the Linux `I2C_FUNCS` ioctl.
    ///
    /// This can be used before selecting a peripheral address.
    pub fn query(path: impl AsRef<Path>) -> Result<Self, LinuxI2CError> {
        let adapter = File::open(path)?;
        let mut mask: libc::c_ulong = 0;
        // SAFETY: The adapter owns the fd, and I2C_FUNCS writes one unsigned long
        // to the supplied pointer while the call is active.
        let status = unsafe {
            libc::ioctl(
                adapter.as_raw_fd(),
                I2C_FUNCS as _,
                &mut mask as *mut libc::c_ulong,
            )
        };
        if status == -1 {
            return Err(io::Error::last_os_error().into());
        }
        Ok(Self(mask))
    }

    /// The mask of Linux `I2C_FUNC_*` capability bits.
    pub const fn bits(self) -> libc::c_ulong {
        self.0
    }

    /// Whether the adapter supports plain I2C transfers, including combined transactions.
    pub const fn supports_i2c(self) -> bool {
        self.0 & I2C_FUNC_I2C != 0
    }

    /// Whether the adapter supports both SMBus read and write byte data commands.
    pub const fn supports_smbus_byte_data(self) -> bool {
        self.0 & I2C_FUNC_SMBUS_BYTE_DATA == I2C_FUNC_SMBUS_BYTE_DATA
    }
}

/// Newtype around [`i2cdev::linux::LinuxI2CDevice`] that implements the `embedded-hal` traits
///
/// [`i2cdev::linux::LinuxI2CDevice`]: https://docs.rs/i2cdev/0.5.0/i2cdev/linux/struct.LinuxI2CDevice.html
pub struct I2cdev {
    inner: i2cdev::linux::LinuxI2CDevice,
    path: PathBuf,
    address: Option<u16>,
    address_needs_refresh: bool,
}

impl I2cdev {
    /// See [`i2cdev::linux::LinuxI2CDevice::new`][0] for details.
    ///
    /// [0]: https://docs.rs/i2cdev/0.5.0/i2cdev/linux/struct.LinuxI2CDevice.html#method.new
    pub fn new<P>(path: P) -> Result<Self, i2cdev::linux::LinuxI2CError>
    where
        P: AsRef<Path>,
    {
        let dev = I2cdev {
            path: path.as_ref().to_path_buf(),
            inner: i2cdev::linux::LinuxI2CDevice::new(path, 0)?,
            address: None,
            address_needs_refresh: false,
        };
        Ok(dev)
    }

    /// Reads one byte from the register identified by an SMBus command byte.
    ///
    /// The peripheral address is a 7-bit address. This uses the adapter's
    /// SMBus byte-data read operation.
    pub fn read_smbus_byte_data(&mut self, address: u8, command: u8) -> Result<u8, I2CError> {
        self.set_address(u16::from(address))?;
        self.inner
            .smbus_read_byte_data(command)
            .map_err(I2CError::from)
    }

    /// Writes one byte to the register identified by an SMBus command byte.
    ///
    /// The peripheral address is a 7-bit address. This uses the adapter's
    /// SMBus byte-data write operation.
    pub fn write_smbus_byte_data(
        &mut self,
        address: u8,
        command: u8,
        value: u8,
    ) -> Result<(), I2CError> {
        self.set_address(u16::from(address))?;
        self.inner
            .smbus_write_byte_data(command, value)
            .map_err(I2CError::from)
    }

    fn set_address(&mut self, address: u16) -> Result<(), i2cdev::linux::LinuxI2CError> {
        if self.address != Some(address) {
            self.inner = i2cdev::linux::LinuxI2CDevice::new(&self.path, address)?;
            self.address = Some(address);
        } else if self.address_needs_refresh {
            self.inner.set_slave_address(address)?;
        }
        self.address_needs_refresh = false;
        Ok(())
    }
}

impl ops::Deref for I2cdev {
    type Target = i2cdev::linux::LinuxI2CDevice;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl ops::DerefMut for I2cdev {
    fn deref_mut(&mut self) -> &mut Self::Target {
        // A caller can change the selected address through this borrow.
        self.address_needs_refresh = true;
        &mut self.inner
    }
}

mod embedded_hal_impl {
    use super::*;
    use embedded_hal::i2c::ErrorType;
    use embedded_hal::i2c::{I2c, Operation as I2cOperation, SevenBitAddress, TenBitAddress};
    use i2cdev::core::{I2CMessage, I2CTransfer};
    use i2cdev::linux::LinuxI2CMessage;
    impl ErrorType for I2cdev {
        type Error = I2CError;
    }

    impl I2c<TenBitAddress> for I2cdev {
        fn transaction(
            &mut self,
            address: u16,
            operations: &mut [I2cOperation],
        ) -> Result<(), Self::Error> {
            // Map operations from generic to linux objects
            let mut messages: Vec<_> = operations
                .as_mut()
                .iter_mut()
                .map(|a| match a {
                    I2cOperation::Write(w) => LinuxI2CMessage::write(w),
                    I2cOperation::Read(r) => LinuxI2CMessage::read(r),
                })
                .collect();

            self.set_address(address)?;
            self.inner
                .transfer(&mut messages)
                .map(drop)
                .map_err(|err| I2CError { err })
        }
    }

    impl I2c<SevenBitAddress> for I2cdev {
        fn transaction(
            &mut self,
            address: u8,
            operations: &mut [I2cOperation],
        ) -> Result<(), Self::Error> {
            I2c::<TenBitAddress>::transaction(self, u16::from(address), operations)
        }
    }
}

/// Error type wrapping [LinuxI2CError](i2cdev::linux::LinuxI2CError) to implement [embedded_hal::i2c::ErrorKind]
#[derive(Debug)]
pub struct I2CError {
    err: i2cdev::linux::LinuxI2CError,
}

impl I2CError {
    /// Fetch inner (concrete) [`LinuxI2CError`]
    pub fn inner(&self) -> &i2cdev::linux::LinuxI2CError {
        &self.err
    }
}

impl From<i2cdev::linux::LinuxI2CError> for I2CError {
    fn from(err: i2cdev::linux::LinuxI2CError) -> Self {
        Self { err }
    }
}

impl fmt::Display for I2CError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.err)
    }
}

impl std::error::Error for I2CError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.err)
    }
}

impl embedded_hal::i2c::Error for I2CError {
    fn kind(&self) -> embedded_hal::i2c::ErrorKind {
        use embedded_hal::i2c::ErrorKind;
        use nix::errno::Errno::*;

        let errno = match &self.err {
            i2cdev::linux::LinuxI2CError::Errno(e) => nix::Error::from_raw(*e),
            i2cdev::linux::LinuxI2CError::Io(e) => match e.raw_os_error() {
                Some(r) => nix::Error::from_raw(r),
                None => return ErrorKind::Other,
            },
        };

        // https://www.kernel.org/doc/html/latest/i2c/fault-codes.html
        match errno {
            EBUSY | EINVAL | EIO => ErrorKind::Bus,
            EAGAIN => ErrorKind::ArbitrationLoss,
            ENODEV => ErrorKind::NoAcknowledge(NoAcknowledgeSource::Data),
            ENXIO => ErrorKind::NoAcknowledge(NoAcknowledgeSource::Address),
            _ => ErrorKind::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_i2c_and_smbus_capabilities_independently() {
        let smbus_only = I2cAdapterCapabilities(I2C_FUNC_SMBUS_BYTE_DATA);
        assert!(!smbus_only.supports_i2c());
        assert!(smbus_only.supports_smbus_byte_data());

        let i2c_with_smbus_read = I2cAdapterCapabilities(I2C_FUNC_I2C | 0x0008_0000);
        assert_eq!(i2c_with_smbus_read.bits(), 0x0008_0001);
        assert!(i2c_with_smbus_read.supports_i2c());
        assert!(!i2c_with_smbus_read.supports_smbus_byte_data());
    }

    #[test]
    fn rejects_a_non_adapter_device() {
        let error = io::Error::from(I2cAdapterCapabilities::query("/dev/null").unwrap_err());
        assert_eq!(error.raw_os_error(), Some(libc::ENOTTY));
    }
}
