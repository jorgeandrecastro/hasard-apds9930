//! Decoded `STATUS` register.

use crate::register::{STATUS_AINT, STATUS_AVALID, STATUS_PINT, STATUS_PVALID};

/// Decoded `STATUS` register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Status {
    /// A new ALS measurement is available.
    pub light_valid: bool,
    /// A new proximity measurement is available.
    pub proximity_valid: bool,
    /// ALS interrupt flag.
    pub light_interrupt: bool,
    /// Proximity interrupt flag.
    pub proximity_interrupt: bool,
}

impl Status {
    /// Decodes a `STATUS` register value.
    pub const fn from_byte(byte: u8) -> Self {
        Self {
            light_valid: byte & STATUS_AVALID != 0,
            proximity_valid: byte & STATUS_PVALID != 0,
            light_interrupt: byte & STATUS_AINT != 0,
            proximity_interrupt: byte & STATUS_PINT != 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_every_flag() {
        let s = Status::from_byte(0b0011_0011);
        assert!(s.light_valid);
        assert!(s.proximity_valid);
        assert!(s.light_interrupt);
        assert!(s.proximity_interrupt);
        assert_eq!(Status::from_byte(0), Status::default());
    }

    #[test]
    fn reserved_bits_are_ignored() {
        assert_eq!(Status::from_byte(0b1000_1100), Status::default());
    }
}
