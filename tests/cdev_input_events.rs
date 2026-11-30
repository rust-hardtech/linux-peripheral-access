#![cfg(all(feature = "gpio_cdev", target_os = "linux"))]

use embedded_hal::digital::InputPin;
use linux_peripheral_access::gpio_cdev::{Chip, EventRequestFlags, EventType, LineRequestFlags};
use linux_peripheral_access::CdevInputEvents;
use std::{env, fs};

#[test]
#[ignore = "requires an exclusive gpio-sim line and its pull attribute"]
fn edge_input_reads_levels_and_events_from_the_same_request() {
    let mut chip = Chip::new(env::var_os("GPIO_SIM_CHIP").unwrap()).unwrap();
    let line = chip.get_line(0).unwrap();
    let pull = env::var_os("GPIO_SIM_LINE_PULL").unwrap();

    for active_low in [false, true] {
        fs::write(&pull, "pull-down").unwrap();
        let mut flags = LineRequestFlags::INPUT;
        if active_low {
            flags |= LineRequestFlags::ACTIVE_LOW;
        }
        let events = line
            .events(flags, EventRequestFlags::BOTH_EDGES, "edge-input-test")
            .unwrap();
        let mut pin = CdevInputEvents::new(events).unwrap();
        assert!(pin.is_low().unwrap());

        fs::write(&pull, "pull-up").unwrap();
        let high = pin.read_event().unwrap();
        assert!(pin.is_high().unwrap());
        assert_eq!(
            high.event_type(),
            if active_low {
                EventType::FallingEdge
            } else {
                EventType::RisingEdge
            }
        );

        fs::write(&pull, "pull-down").unwrap();
        let low = pin.read_event().unwrap();
        assert!(pin.is_low().unwrap());
        assert_eq!(
            low.event_type(),
            if active_low {
                EventType::RisingEdge
            } else {
                EventType::FallingEdge
            }
        );
        assert!(low.timestamp() > high.timestamp());
    }
}
