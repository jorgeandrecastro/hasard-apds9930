//! Driver timing and safety options.

/// Timing and safety options of the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Config {
    /// Wait after setting the power-on bit, in ms (datasheet: 4.5 ms).
    pub wakeup_delay_ms: u32,
    /// Read back and compare every register write.
    pub verify_writes: bool,
    /// Check at [`init`](crate::Apds9930::init) that the `ID` register holds
    /// a known APDS-9930 identifier (detects a missing or wrong device).
    pub probe_on_init: bool,
}

impl Config {
    /// Datasheet-based defaults, with write verification and probing enabled.
    pub const DEFAULT: Self = Self {
        wakeup_delay_ms: 10,
        verify_writes: true,
        probe_on_init: true,
    };

    /// Returns a copy with another wake-up wait.
    #[must_use]
    pub const fn with_wakeup_delay_ms(mut self, ms: u32) -> Self {
        self.wakeup_delay_ms = ms;
        self
    }

    /// Returns a copy with write verification switched on or off.
    #[must_use]
    pub const fn with_verify_writes(mut self, verify: bool) -> Self {
        self.verify_writes = verify;
        self
    }

    /// Returns a copy with the init-time probe switched on or off.
    #[must_use]
    pub const fn with_probe_on_init(mut self, probe: bool) -> Self {
        self.probe_on_init = probe;
        self
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_strict() {
        let c = Config::default();
        assert_eq!(c.wakeup_delay_ms, 10);
        assert!(c.verify_writes);
        assert!(c.probe_on_init);
        assert_eq!(c, Config::DEFAULT);
    }

    #[test]
    fn builders_keep_the_other_fields() {
        let c = Config::DEFAULT
            .with_wakeup_delay_ms(20)
            .with_verify_writes(false)
            .with_probe_on_init(false);
        assert_eq!(c.wakeup_delay_ms, 20);
        assert!(!c.verify_writes);
        assert!(!c.probe_on_init);
    }
}
