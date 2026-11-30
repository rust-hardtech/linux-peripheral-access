// Modified for Linux Peripheral Access: borrow the serial port descriptor.
//! Implementation of [`embedded-hal`] serial traits
//!
//! [`embedded-hal`]: https://docs.rs/embedded-hal

use serialport::{SerialPortBuilder, TTYPort};
use std::fmt;
use std::io::{ErrorKind as IoErrorKind, Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};

/// Newtype around [`serialport::TTYPort`] that implements
/// the `embedded-hal` traits.
///
/// Use [`AsFd`] to borrow the port for readiness APIs such as `poll`.
pub struct Serial(pub TTYPort);

impl Serial {
    /// Open a `serialport::TTYPort` by providing the port path and baud rate
    pub fn open(path: String, baud_rate: u32) -> Result<Serial, serialport::Error> {
        Ok(Serial(serialport::new(path, baud_rate).open_native()?))
    }

    /// Open a `serialport::TTYPort` by providing `serialport::SerialPortBuilder`
    pub fn open_from_builder(builder: SerialPortBuilder) -> Result<Serial, serialport::Error> {
        Ok(Serial(builder.open_native()?))
    }

    /// Borrow this port for blocking, buffer-based `embedded-io` reads and writes.
    /// Each read or write uses the port's configured timeout, with errors returned as
    /// [`std::io::Error`]. Enable the `serial-embedded-io` feature to use this method.
    #[cfg(feature = "serial-embedded-io")]
    pub fn as_embedded_io(
        &mut self,
    ) -> impl embedded_io::Read<Error = std::io::Error> + embedded_io::Write + '_ {
        EmbeddedIo(&mut self.0)
    }
}

#[cfg(feature = "serial-embedded-io")]
struct EmbeddedIo<'a>(&'a mut TTYPort);

#[cfg(feature = "serial-embedded-io")]
impl embedded_io::ErrorType for EmbeddedIo<'_> {
    type Error = std::io::Error;
}

#[cfg(feature = "serial-embedded-io")]
impl embedded_io::Read for EmbeddedIo<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        Read::read(self.0, buf)
    }
}

#[cfg(feature = "serial-embedded-io")]
impl embedded_io::Write for EmbeddedIo<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        match Write::write(self.0, buf)? {
            0 => Err(IoErrorKind::WriteZero.into()),
            written => Ok(written),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Write::flush(self.0)
    }
}

/// Helper to convert std::io::Error to the nb::Error
fn translate_io_errors(err: std::io::Error) -> nb::Error<SerialError> {
    match err.kind() {
        IoErrorKind::WouldBlock | IoErrorKind::TimedOut | IoErrorKind::Interrupted => {
            nb::Error::WouldBlock
        }
        err => nb::Error::Other(SerialError { err }),
    }
}

impl embedded_hal_nb::serial::ErrorType for Serial {
    type Error = SerialError;
}

impl embedded_hal_nb::serial::Read<u8> for Serial {
    fn read(&mut self) -> nb::Result<u8, Self::Error> {
        let mut buffer = [0; 1];
        let bytes_read = self.0.read(&mut buffer).map_err(translate_io_errors)?;
        if bytes_read == 1 {
            Ok(buffer[0])
        } else {
            Err(nb::Error::WouldBlock)
        }
    }
}

impl embedded_hal_nb::serial::Write<u8> for Serial {
    fn write(&mut self, word: u8) -> nb::Result<(), Self::Error> {
        self.0.write(&[word]).map_err(translate_io_errors)?;
        Ok(())
    }

    fn flush(&mut self) -> nb::Result<(), Self::Error> {
        self.0.flush().map_err(translate_io_errors)
    }
}

impl AsFd for Serial {
    fn as_fd(&self) -> BorrowedFd<'_> {
        // SAFETY: TTYPort owns the fd and keeps it open for the lifetime of &self.
        unsafe { BorrowedFd::borrow_raw(self.0.as_raw_fd()) }
    }
}

/// Error type wrapping [io::ErrorKind](IoErrorKind) to implement [embedded_hal::serial::ErrorKind]
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SerialError {
    err: IoErrorKind,
}

impl SerialError {
    /// Fetch inner (concrete) [`IoErrorKind`]
    pub fn inner(&self) -> &IoErrorKind {
        &self.err
    }
}

impl fmt::Display for SerialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.err)
    }
}

impl std::error::Error for SerialError {}

impl embedded_hal_nb::serial::Error for SerialError {
    #[allow(clippy::match_single_binding)]
    fn kind(&self) -> embedded_hal_nb::serial::ErrorKind {
        use embedded_hal_nb::serial::ErrorKind::*;
        // TODO: match any errors here if we can find any that are relevant
        Other
    }
}

#[cfg(test)]
mod test {
    use embedded_hal_nb::serial::{Read, Write};
    use std::io::{Read as IoRead, Write as IoWrite};

    use super::*;

    fn create_pty_and_serial() -> (std::fs::File, Serial) {
        let (master, _slave, name) =
            openpty::openpty(None, None, None).expect("Creating pty failed");
        let serial = Serial::open(name, 9600).expect("Creating TTYPort failed");
        (master, serial)
    }

    #[test]
    fn create_serial_from_builder() {
        let (_master, _slave, name) =
            openpty::openpty(None, None, None).expect("Creating pty failed");
        let builder = serialport::new(name, 9600);
        let _serial = Serial::open_from_builder(builder).expect("Creating TTYPort failed");
    }

    #[test]
    fn test_empty_read() {
        let (mut _master, mut serial) = create_pty_and_serial();
        assert_eq!(Err(nb::Error::WouldBlock), serial.read());
    }

    #[test]
    fn test_read() {
        let (mut master, mut serial) = create_pty_and_serial();
        master.write_all(&[1]).expect("Write failed");
        assert_eq!(Ok(1), serial.read());
    }

    #[test]
    fn test_write() {
        let (mut master, mut serial) = create_pty_and_serial();
        serial.write(2).expect("Write failed");
        let mut buf = [0; 2];
        assert_eq!(1, master.read(&mut buf).unwrap());
        assert_eq!(buf, [2, 0]);
    }

    #[cfg(feature = "serial-embedded-io")]
    #[test]
    fn embedded_io_exchanges_buffers_with_pty() {
        use std::time::Duration;

        fn receive(port: &mut impl embedded_io::Read, buffer: &mut [u8]) -> usize {
            port.read(buffer).unwrap()
        }

        let (mut master, mut serial) = create_pty_and_serial();
        serialport::SerialPort::set_timeout(&mut serial.0, Duration::from_millis(50)).unwrap();
        let mut port = serial.as_embedded_io();

        let incoming = [0x00, 0x0a, 0xa5];
        master.write_all(&incoming).unwrap();
        let mut buffer = [0; 8];
        let count = receive(&mut port, &mut buffer);
        assert!((1..=incoming.len()).contains(&count));
        embedded_io::Read::read_exact(&mut port, &mut buffer[count..incoming.len()]).unwrap();
        assert_eq!(&buffer[..incoming.len()], &incoming);

        let outgoing = [0x55, 0x11, 0xff];
        embedded_io::Write::write_all(&mut port, &outgoing).unwrap();
        embedded_io::Write::flush(&mut port).unwrap();
        let mut received = [0; 3];
        master.read_exact(&mut received).unwrap();
        assert_eq!(received, outgoing);
        println!("embedded-io: initial read={count} bytes, rx={incoming:02x?}, tx={received:02x?}");
    }

    #[cfg(feature = "serial-embedded-io")]
    #[test]
    fn embedded_io_preserves_timeout_and_accepts_empty_buffers() {
        use std::time::Duration;

        let (_master, mut serial) = create_pty_and_serial();
        serialport::SerialPort::set_timeout(&mut serial.0, Duration::from_millis(25)).unwrap();
        let mut port = serial.as_embedded_io();

        assert_eq!(embedded_io::Read::read(&mut port, &mut []).unwrap(), 0);
        assert_eq!(embedded_io::Write::write(&mut port, &[]).unwrap(), 0);
        let error = embedded_io::Read::read(&mut port, &mut [0]).unwrap_err();
        assert_eq!(
            embedded_io::Error::kind(&error),
            embedded_io::ErrorKind::TimedOut
        );
        println!(
            "embedded-io: empty read and write=0, idle={:?}",
            error.kind()
        );
    }
}
