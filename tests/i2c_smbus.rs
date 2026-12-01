#![cfg(all(feature = "i2c", target_os = "linux"))]

use std::{fs, path::Path};

use linux_peripheral_access::{
    i2cdev::{
        core::I2CDevice,
        linux::{LinuxI2CDevice, LinuxI2CError},
    },
    I2cAdapterCapabilities, I2cdev,
};

#[test]
#[ignore = "requires an isolated i2c-stub adapter with chips at 0x50 and 0x51"]
fn addresses_smbus_byte_data_reads_and_writes() -> Result<(), Box<dyn std::error::Error>> {
    const A: u8 = 0x50;
    const B: u8 = 0x51;
    const COMMAND: u8 = 0x12;

    let path =
        fs::canonicalize(std::env::var_os("I2C_STUB_ADAPTER").expect("i2c-stub device path"))?;
    let node = path.file_name().expect("I2C adapter device name");
    let name = fs::read_to_string(Path::new("/sys/class/i2c-dev").join(node).join("name"))?;
    assert_eq!(name.trim(), "SMBus stub driver");
    let caps = I2cAdapterCapabilities::query(&path)?;
    assert!(!caps.supports_i2c());
    assert!(caps.supports_smbus_byte_data());

    let mut raw_a = LinuxI2CDevice::new(&path, u16::from(A))?;
    let mut raw_b = LinuxI2CDevice::new(&path, u16::from(B))?;
    raw_a.smbus_write_byte_data(COMMAND, 0x5a)?;
    raw_b.smbus_write_byte_data(COMMAND, 0xa5)?;

    let mut bus = I2cdev::new(&path)?;
    for (address, expected) in [(A, 0x5a), (B, 0xa5), (A, 0x5a)] {
        let actual = bus.read_smbus_byte_data(address, COMMAND)?;
        println!("Read {address:#04x}, command {COMMAND:#04x}: {actual:#04x}");
        assert_eq!(actual, expected);
    }

    // Changing the underlying selection must not redirect the addressed write.
    bus.set_slave_address(u16::from(B))?;
    bus.write_smbus_byte_data(A, COMMAND, 0xc3)?;
    let updated = raw_a.smbus_read_byte_data(COMMAND)?;
    let untouched = raw_b.smbus_read_byte_data(COMMAND)?;
    println!("After addressed write: {A:#04x}={updated:#04x}, {B:#04x}={untouched:#04x}");
    assert_eq!((updated, untouched), (0xc3, 0xa5));

    let error = bus.read_smbus_byte_data(0x52, COMMAND).unwrap_err();
    println!("Missing device: {error}");
    assert!(matches!(
        error.inner(),
        LinuxI2CError::Errno(code) if *code == nix::libc::ENODEV
    ));
    assert_eq!(bus.read_smbus_byte_data(A, COMMAND)?, 0xc3);
    Ok(())
}
