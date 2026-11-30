// Modified for Linux Peripheral Access: timer example crate path and periodic timing.
//! Implementation of [`embedded-hal`] timer traits
//!
//! [`embedded-hal`]: https://docs.rs/embedded-hal

use core::convert::Infallible;
use std::time::{Duration, Instant};

/// Marker trait that indicates that a timer is periodic
pub trait Periodic {}

/// A count down timer
///
/// Note that this is borrowed from `embedded-hal` 0.2.x and will be in use until the `1.x` version provides one.
///
/// # Contract
///
/// - `self.start(count); block!(self.wait());` MUST block for AT LEAST the time specified by
///   `count`.
///
/// *Note* that the implementer doesn't necessarily have to be a *downcounting* timer; it could also
/// be an *upcounting* timer as long as the above contract is upheld.
///
/// # Examples
///
/// You can use this timer to create delays
///
/// ```
/// use std::time::Duration;
/// use nb::block;
/// use linux_peripheral_access::{CountDown, SysTimer};
///
/// fn main() {
///     let mut led: Led = {
///         // ..
/// #       Led
///     };
///     let mut timer = SysTimer::new();
///
///     Led.on();
///     timer.start(Duration::from_millis(1000)).unwrap();
///     block!(timer.wait()); // blocks for 1 second
///     Led.off();
/// }
///
/// # use core::convert::Infallible;
/// # struct Seconds(u32);
/// # trait U32Ext { fn s(self) -> Seconds; }
/// # impl U32Ext for u32 { fn s(self) -> Seconds { Seconds(self) } }
/// # struct Led;
/// # impl Led {
/// #     pub fn off(&mut self) {}
/// #     pub fn on(&mut self) {}
/// # }
/// ```
pub trait CountDown {
    /// An enumeration of `CountDown` errors.
    ///
    /// For infallible implementations, will be `Infallible`
    type Error: core::fmt::Debug;

    /// The unit of time used by this timer
    type Time;

    /// Starts a new count down
    fn start<T>(&mut self, count: T) -> Result<(), Self::Error>
    where
        T: Into<Self::Time>;

    /// Non-blockingly "waits" until the count down finishes
    ///
    /// # Contract
    ///
    /// - If `Self: Periodic`, the timer will start a new count down right after the last one
    ///   finishes.
    /// - Otherwise the behavior of calling `wait` after the last call returned `Ok` is UNSPECIFIED.
    ///   Implementers are suggested to panic on this scenario to signal a programmer error.
    fn wait(&mut self) -> nb::Result<(), Self::Error>;
}

impl<T: CountDown> CountDown for &mut T {
    type Error = T::Error;

    type Time = T::Time;

    fn start<TIME>(&mut self, count: TIME) -> Result<(), Self::Error>
    where
        TIME: Into<Self::Time>,
    {
        T::start(self, count)
    }

    fn wait(&mut self) -> nb::Result<(), Self::Error> {
        T::wait(self)
    }
}

/// A periodic timer based on [`std::time::Instant`][instant], which is a
/// monotonically nondecreasing clock.
///
/// Periods are anchored to the most recent call to [`CountDown::start`].
/// Several elapsed periods produce a single ready result, with the next period
/// still due on the original schedule.
///
/// [instant]: https://doc.rust-lang.org/std/time/struct.Instant.html
pub struct SysTimer {
    start: Instant,
    duration: Duration,
}

impl SysTimer {
    /// Create a new timer instance.
    ///
    /// The `duration` will be initialized to 0, so make sure to call `start`
    /// with your desired timer duration before calling `wait`.
    pub fn new() -> SysTimer {
        SysTimer {
            start: Instant::now(),
            duration: Duration::from_millis(0),
        }
    }

    fn wait_at(&mut self, now: Instant) -> nb::Result<(), Infallible> {
        if self.duration.is_zero() {
            return Ok(());
        }

        let elapsed = now - self.start;
        if elapsed < self.duration {
            return Err(nb::Error::WouldBlock);
        }

        const NANOS_PER_SECOND: u128 = 1_000_000_000;
        let remainder = elapsed.as_nanos() % self.duration.as_nanos();
        // The remainder fits in a Duration because it is shorter than one period.
        let since_boundary = Duration::new(
            (remainder / NANOS_PER_SECOND) as u64,
            (remainder % NANOS_PER_SECOND) as u32,
        );
        self.start = now - since_boundary;
        Ok(())
    }
}

impl Default for SysTimer {
    fn default() -> SysTimer {
        SysTimer::new()
    }
}

impl CountDown for SysTimer {
    type Error = Infallible;
    type Time = Duration;

    fn start<T>(&mut self, count: T) -> Result<(), Self::Error>
    where
        T: Into<Self::Time>,
    {
        self.start = Instant::now();
        self.duration = count.into();
        Ok(())
    }

    fn wait(&mut self) -> nb::Result<(), Self::Error> {
        self.wait_at(Instant::now())
    }
}

impl Periodic for SysTimer {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_poll_keeps_the_original_period_boundaries() {
        let origin = Instant::now();
        let mut timer = SysTimer {
            start: origin,
            duration: Duration::from_millis(100),
        };

        assert_eq!(
            timer.wait_at(origin + Duration::from_millis(99)),
            Err(nb::Error::WouldBlock)
        );
        assert_eq!(timer.wait_at(origin + Duration::from_millis(150)), Ok(()));
        assert_eq!(
            timer.wait_at(origin + Duration::from_millis(199)),
            Err(nb::Error::WouldBlock)
        );
        assert_eq!(timer.wait_at(origin + Duration::from_millis(200)), Ok(()));
    }

    #[test]
    fn missed_periods_produce_one_ready_result() {
        let origin = Instant::now();
        let mut timer = SysTimer {
            start: origin,
            duration: Duration::from_millis(100),
        };
        let late_poll = origin + Duration::from_millis(350);

        assert_eq!(timer.wait_at(late_poll), Ok(()));
        assert_eq!(timer.wait_at(late_poll), Err(nb::Error::WouldBlock));
        assert_eq!(timer.wait_at(origin + Duration::from_millis(400)), Ok(()));
    }

    #[test]
    fn zero_duration_is_always_ready() {
        let mut timer = SysTimer::new();
        timer.start(Duration::ZERO).unwrap();
        assert_eq!(timer.wait(), Ok(()));
        assert_eq!(timer.wait(), Ok(()));
    }

    /// Ensure that a 100 ms delay takes at least 100 ms,
    /// but not longer than 500 ms.
    #[test]
    fn test_delay() {
        let mut timer = SysTimer::new();
        let before = Instant::now();
        timer.start(Duration::from_millis(100)).unwrap();
        nb::block!(timer.wait()).unwrap();
        let after = Instant::now();
        let duration_ms = (after - before).as_millis();
        assert!(duration_ms >= 100);
        assert!(duration_ms < 500);
    }

    /// Check successive deadlines against the original start time.
    #[test]
    fn test_periodic() {
        let mut timer = SysTimer::new();
        let before = Instant::now();
        timer.start(Duration::from_millis(100)).unwrap();
        nb::block!(timer.wait()).unwrap();
        let first_elapsed = before.elapsed().as_millis();
        assert!((100..500).contains(&first_elapsed));

        nb::block!(timer.wait()).unwrap();
        let second_elapsed = before.elapsed().as_millis();
        assert!((200..1000).contains(&second_elapsed));
    }
}
