#![cfg(all(feature = "serial", target_os = "linux"))]

use embedded_hal_nb::serial::Read as SerialRead;
use linux_peripheral_access::{serialport, Serial};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd};
use std::time::Duration;

#[test]
fn borrowed_descriptor_can_be_duplicated_without_consuming_the_serial_port() {
    let (mut master, _slave, path) = openpty::openpty(None, None, None).unwrap();
    let builder = serialport::new(path, 9600).timeout(Duration::from_secs(1));
    let mut serial = Serial::open_from_builder(builder).unwrap();

    let fd = serial.as_fd();
    assert_eq!(fd.as_raw_fd(), serial.0.as_raw_fd());
    let mut duplicate = File::from(fd.try_clone_to_owned().unwrap());

    master.write_all(b"A").unwrap();
    let mut sample = [0];
    duplicate.read_exact(&mut sample).unwrap();
    assert_eq!(sample, *b"A");

    drop(duplicate);
    master.write_all(b"B").unwrap();
    assert_eq!(SerialRead::read(&mut serial), Ok(b'B'));
}
