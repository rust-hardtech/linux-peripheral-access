// Modified for Linux Peripheral Access: crate overview.
//! Linux Peripheral Access connects Rust programs to peripherals through
//! Linux device interfaces.
//!
//! The adapters implement relevant [`embedded-hal`] and [`embedded-hal-nb`]
//! traits so drivers written against those traits can run on a Linux host.
//! Enable the Cargo feature for the interface your application uses.
//!
//! - `i2c` provides `I2cdev` for `/dev/i2c-*` adapters.
//! - `spi` provides `SpidevDevice` and `SpidevBus` for `/dev/spidev*`.
//! - `gpio_cdev` provides `CdevPin` for GPIO character devices, and
//!   `gpio_sysfs` provides `SysfsPin` for legacy sysfs GPIO.
//! - `serial` provides `Serial` for Linux TTY devices.
//!
//! [`embedded-hal`]: https://docs.rs/embedded-hal
//! [`embedded-hal-nb`]: https://docs.rs/embedded-hal-nb

#![deny(missing_docs)]

#[cfg(feature = "serial-embedded-io")]
pub use embedded_io;
#[cfg(feature = "i2c")]
pub use i2cdev;
pub use nb;
#[cfg(feature = "serial")]
pub use serialport;
#[cfg(feature = "spi")]
pub use spidev;

#[cfg(feature = "gpio_sysfs")]
pub use sysfs_gpio;

#[cfg(feature = "gpio_cdev")]
pub use gpio_cdev;
#[cfg(feature = "gpio_sysfs")]
/// Sysfs Pin wrapper module
mod sysfs_pin;

#[cfg(feature = "gpio_cdev")]
mod cdev_input_events;
#[cfg(feature = "gpio_cdev")]
pub use cdev_input_events::CdevInputEvents;

#[cfg(feature = "gpio_cdev")]
/// Cdev Pin wrapper module
mod cdev_pin;

#[cfg(feature = "gpio_cdev")]
/// Cdev pin re-export
pub use cdev_pin::{CdevPin, CdevPinError};

#[cfg(feature = "gpio_sysfs")]
/// Sysfs pin re-export
pub use sysfs_pin::{SysfsPin, SysfsPinError};

mod delay;
#[cfg(feature = "i2c")]
mod i2c;
#[cfg(feature = "serial")]
mod serial;
#[cfg(feature = "spi")]
mod spi;
mod timer;

pub use crate::delay::Delay;
#[cfg(feature = "i2c")]
pub use crate::i2c::{I2CError, I2cAdapterCapabilities, I2cdev};
#[cfg(feature = "serial")]
pub use crate::serial::{Serial, SerialError};
#[cfg(feature = "spi")]
pub use crate::spi::{SPIError, SpidevBus, SpidevDevice};
pub use crate::timer::{CountDown, Periodic, SysTimer};
