# Linux Peripheral Access

<!-- Documentation updated by rust-hardtech. -->

Read sensors, exchange data with SPI peripherals, control GPIO lines, and
communicate with serial devices from a Rust application on Linux. The adapters
implement `embedded-hal` or `embedded-hal-nb` traits so compatible drivers can
use the Linux device interfaces.

## Read a BME280 chip ID

Use a Linux host with an enabled I²C adapter and a BME280 connected in I²C
mode. Follow the module's wiring and voltage requirements. Confirm that your
user can open the adapter's `/dev/i2c-*` device node. The example uses
`/dev/i2c-1` and the 7-bit address `0x76`. Set the path and address to match
your setup. The BME280 also supports `0x77`, depending on its address pin.

Check out this repository beside your Cargo binary project, then add these
dependencies to the binary project's `Cargo.toml`.

```toml
[dependencies]
embedded-hal = "1"
linux-peripheral-access = { path = "../linux-peripheral-access", default-features = false, features = ["i2c"] }
```

Put this code in the binary project's `src/main.rs`.

```rust
use embedded_hal::i2c::I2c;
use linux_peripheral_access::{I2cAdapterCapabilities, I2cdev};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "/dev/i2c-1";
    if !I2cAdapterCapabilities::query(path)?.supports_i2c() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "the adapter does not support combined I2C transfers",
        ).into());
    }

    let mut bus = I2cdev::new(path)?;
    let mut id = [0];
    bus.write_read(0x76_u8, &[0xd0], &mut id)?;
    println!("BME280 chip ID = {:#04x}", id[0]);
    Ok(())
}
```

Run `cargo run` in the binary project. The capability check reads what the
Linux adapter supports before the program addresses the BME280. An SMBus-only
adapter can report support for SMBus byte data while lacking combined I²C
transfers. See the [Linux adapter capability reference][i2c-funcs].

For peripherals with SMBus byte-data registers, use
`I2cdev::read_smbus_byte_data(address, command)` and
`I2cdev::write_smbus_byte_data(address, command, value)`. The address is
7-bit. `I2cAdapterCapabilities::supports_smbus_byte_data()` reports whether
the adapter supports both operations.

The combined transaction selects register `0xd0` and reads one byte. A BME280
returns `0x60` as documented in the [Bosch BME280 datasheet][bme280]. The repository's
[`transactional-i2c` example](examples/transactional-i2c.rs) shows how to
express the same transaction shape as a list of operations. Its sample
address and command must be adapted to the attached peripheral.

[bme280]: https://www.bosch-sensortec.com/media/boschsensortec/downloads/datasheets/bst-bme280-ds002.pdf
[i2c-funcs]: https://docs.kernel.org/i2c/functionality.html

## Choose the interfaces you need

Linux must expose the device interface, and the application must have
permission to open it. All five interface features below are enabled by default.
Use `default-features = false` to select the ones your application needs.

| Interface | Cargo feature | Linux requirement |
| --- | --- | --- |
| I²C | `i2c` | An adapter exposed as `/dev/i2c-N` and a peripheral on that bus |
| SPI | `spi` | A peripheral exposed through the kernel's `spidev` driver as `/dev/spidevB.C` |
| GPIO | `gpio_cdev` | An available line on a GPIO character device such as `/dev/gpiochip0` |
| Legacy GPIO | `gpio_sysfs` | A kernel and device that expose the legacy GPIO sysfs interface |
| Serial | `serial` | A TTY device such as `/dev/ttyUSB0` or `/dev/ttyACM0` with the peer's serial settings |

## Use a blocking serial driver

Enable the optional `serial-embedded-io` feature to use a `Serial` port with
drivers that accept `embedded-io` 0.7. Pass `serial.as_embedded_io()` to the
driver to read and write byte slices. The adapter borrows the open port and
uses its configured timeout for each read or write. Set a nonzero timeout with
the serial port builder when the driver needs to wait for a response.

## Run the software checks

From the repository checkout, use a current stable Rust toolchain on Linux.

```sh
cargo test --all-features
cargo doc --all-features --no-deps --open
```

The tests use software fixtures, including pseudo-terminals for serial I/O.
Run the sensor example with the device connected to verify real I²C
communication.

## License

Licensed under the [MIT License](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option.
