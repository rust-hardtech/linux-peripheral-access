//! Run with `--ignored --test-threads=1` on a dedicated Linux gpio-sim chip.
//! Set `GPIO_SIM_CHIP` to its `/dev/gpiochipN` node and `GPIO_SIM_LINE_VALUE`
//! to its `sim_gpio0/value` attribute.

#![cfg(feature = "gpio_cdev")]

use std::error::Error;
use std::fs;
use std::path::Path;

use embedded_hal::digital::PinState;
use linux_peripheral_access::gpio_cdev::{Chip, LineRequestFlags};
use linux_peripheral_access::CdevPin;

#[test]
#[ignore = "requires a Linux gpio-sim device"]
fn reapplies_output_state_on_active_high_line() -> Result<(), Box<dyn Error>> {
    check_output_levels(LineRequestFlags::empty())
}

#[test]
#[ignore = "requires a Linux gpio-sim device"]
fn reapplies_output_state_on_active_low_line() -> Result<(), Box<dyn Error>> {
    check_output_levels(LineRequestFlags::ACTIVE_LOW)
}

fn check_output_levels(polarity: LineRequestFlags) -> Result<(), Box<dyn Error>> {
    let chip_path = std::env::var_os("GPIO_SIM_CHIP").expect("set GPIO_SIM_CHIP");
    let value_path = std::env::var_os("GPIO_SIM_LINE_VALUE").expect("set GPIO_SIM_LINE_VALUE");
    let value_path = Path::new(&value_path);
    let mut chip = Chip::new(chip_path)?;
    let line = chip.get_line(0)?;
    let handle = line.request(LineRequestFlags::INPUT | polarity, 0, "output-state-test")?;
    let pin = CdevPin::new(handle)?.into_output_pin(PinState::High)?;
    assert_level(value_path, "input to output High", "1")?;

    let pin = pin.into_output_pin(PinState::Low)?;
    assert_level(value_path, "output to output Low", "0")?;

    let _pin = pin.into_output_pin(PinState::High)?;
    assert_level(value_path, "output to output High", "1")
}

fn assert_level(path: &Path, operation: &str, expected: &str) -> Result<(), Box<dyn Error>> {
    let level = fs::read_to_string(path)?;
    println!("{operation}: expected={expected} physical={}", level.trim());
    assert_eq!(level.trim(), expected, "{operation}");
    Ok(())
}
