#![cfg(all(feature = "i2c", target_os = "linux"))]

use embedded_hal::i2c::I2c;
use linux_peripheral_access::i2cdev::{
    core::I2CDevice,
    linux::{LinuxI2CDevice, LinuxI2CError},
};
use linux_peripheral_access::I2cdev;
use std::os::fd::AsRawFd;

fn request_read(bus: &mut I2cdev, address: u8) {
    let error = I2c::<u8>::read(bus, address, &mut [0]).unwrap_err();
    // i2c-stub rejects I2C_RDWR after the library has selected the address.
    assert!(
        matches!(error.inner(), LinuxI2CError::Errno(code) if *code == nix::libc::EOPNOTSUPP),
        "{error}"
    );
}

#[test]
#[ignore = "requires an isolated i2c-stub adapter with chips at 0x50 and 0x51"]
fn reselects_the_requested_address_after_mutating_the_backend() {
    const A: u8 = 0x50;
    const B: u8 = 0x51;
    const REGISTER: u8 = 0x12;

    let path = std::env::var_os("I2C_STUB_ADAPTER").unwrap();
    for (address, marker) in [(A, 0xA1), (B, 0xB2)] {
        let mut device = LinuxI2CDevice::new(&path, u16::from(address)).unwrap();
        device.smbus_write_byte_data(REGISTER, marker).unwrap();
    }

    let mut bus = I2cdev::new(&path).unwrap();
    request_read(&mut bus, A);
    let descriptor = bus.as_raw_fd();
    let initial = bus.smbus_read_byte_data(REGISTER).unwrap();
    println!("Initial request for {A:#04x} selected marker {initial:#04x}");
    assert_eq!(initial, 0xA1);

    bus.set_slave_address(u16::from(B)).unwrap();
    let direct = bus.smbus_read_byte_data(REGISTER).unwrap();
    println!("Direct backend selection of {B:#04x} read marker {direct:#04x}");
    assert_eq!(direct, 0xB2);

    request_read(&mut bus, A);
    let restored = bus.smbus_read_byte_data(REGISTER).unwrap();
    println!("Repeated request for {A:#04x} selected marker {restored:#04x}");
    assert_eq!(restored, 0xA1);
    assert_eq!(bus.as_raw_fd(), descriptor);
}
