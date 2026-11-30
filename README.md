# `linux-embedded-hal`

> Implementation of the [`embedded-hal`] traits for Linux devices

This README has been adapted for the independently maintained
`rust-hardtech/linux-embedded-hal` repository. See [NOTICE](NOTICE) for the
source revision and original attribution.

[`embedded-hal`]: https://crates.io/crates/embedded-hal

## Linux device access

The crate provides user-space adapters for Linux GPIO character devices, legacy
sysfs GPIO, I²C, SPI, and serial ports. With `default-features = false`, enable
the `gpio_cdev`, `gpio_sysfs`, `i2c`, `spi`, or `serial` features as needed.
Add the crate as a path dependency from a checkout of this repository.

For new GPIO code, use `gpio_cdev` to access `/dev/gpiochipN` via `CdevPin`, a
wrapper around the [`gpio-cdev`] line handle. Keep the handle alive while
using the line. For systems that still expose the legacy sysfs GPIO interface,
`gpio_sysfs` provides `SysfsPin`.

[`gpio-cdev`]: https://crates.io/crates/gpio-cdev

## Build and test

Use a current stable Rust toolchain on Linux. From this checkout, run
`cargo test --all-features` for software checks or `cargo doc --no-deps --open`
to open the API documentation locally.

The [transactional I²C example](examples/transactional-i2c.rs) uses a real
Linux device node. Connect an I²C peripheral to a Linux system with an enabled
I²C adapter and access to its `/dev/i2c-*` device node. The example opens
`/dev/i2c-1`, writes `0xAB` to address `0x12`, and reads one byte in the same
transaction. Match the bus path, address, and command to your peripheral's
documentation before running it:

```sh
cargo run --no-default-features --features i2c --example transactional-i2c
```

## License

Licensed under either [Apache License, Version 2.0](LICENSE-APACHE) or the
[MIT License](LICENSE-MIT), at your option.
