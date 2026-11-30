use std::os::fd::{AsFd, BorrowedFd};

use embedded_hal::digital::{ErrorType, InputPin};
use gpio_cdev::{LineEvent, LineEventHandle};

use crate::CdevPinError;

/// GPIO input that reads its level and edge events from the same line request.
///
/// Request the input using [`gpio_cdev::Line::events`], then give that handle
/// to this adapter. [`InputPin`] methods report the physical pin level.
///
/// ```no_run
/// use embedded_hal::digital::InputPin;
/// use linux_peripheral_access::gpio_cdev::{Chip, EventRequestFlags, LineRequestFlags};
/// use linux_peripheral_access::CdevInputEvents;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let mut chip = Chip::new("/dev/gpiochip0")?;
/// let line = chip.get_line(0)?;
/// let events = line.events(LineRequestFlags::INPUT, EventRequestFlags::BOTH_EDGES, "sensor")?;
/// let mut input = CdevInputEvents::new(events)?;
/// println!("Initial high level: {}", input.is_high()?);
/// println!("Next edge: {:?}", input.read_event()?);
/// # Ok(())
/// # }
/// ```
pub struct CdevInputEvents {
    events: LineEventHandle,
    active_low: bool,
}

impl CdevInputEvents {
    /// Takes ownership of an existing input event request.
    pub fn new(events: LineEventHandle) -> Result<Self, CdevPinError> {
        let active_low = events.line().info()?.is_active_low();
        Ok(Self { events, active_low })
    }

    /// Reads the next queued edge, waiting for an event when the queue is empty.
    ///
    /// Edge directions follow the request's logical polarity. A physical
    /// low-to-high transition is a falling edge on an active-low input.
    /// Use [`AsFd`] with a readiness API such as `poll` for a bounded wait.
    pub fn read_event(&mut self) -> Result<LineEvent, CdevPinError> {
        self.events.get_event().map_err(CdevPinError::from)
    }
}

impl ErrorType for CdevInputEvents {
    type Error = CdevPinError;
}

impl InputPin for CdevInputEvents {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(self.events.get_value()? == u8::from(!self.active_low))
    }

    fn is_low(&mut self) -> Result<bool, Self::Error> {
        self.is_high().map(|high| !high)
    }
}

impl AsFd for CdevInputEvents {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.events.as_fd()
    }
}
