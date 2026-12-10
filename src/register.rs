//! APDS-9930 register map and bit masks.

/// Fixed 7-bit I²C address of the APDS-9930.
pub const ADDRESS: u8 = 0x39;

/// Command byte: select a register for a single-byte access.
pub(crate) const CMD_SINGLE: u8 = 0x80;
/// Command byte: select a register and auto-increment it on block accesses.
pub(crate) const CMD_AUTO_INCREMENT: u8 = 0xA0;
/// Command byte: special-function command (no register data).
pub(crate) const CMD_SPECIAL: u8 = 0xE0;

/// Enable register: power, engines and interrupt enables.
pub const ENABLE: u8 = 0x00;
/// ALS ADC integration time (`256 - cycles`, 2.73 ms per cycle).
pub const ATIME: u8 = 0x01;
/// Proximity ADC integration time (`256 - cycles`, 2.73 ms per cycle).
pub const PTIME: u8 = 0x02;
/// Wait time between cycles.
pub const WTIME: u8 = 0x03;
/// ALS interrupt low threshold, low byte.
pub const AILTL: u8 = 0x04;
/// ALS interrupt low threshold, high byte.
pub const AILTH: u8 = 0x05;
/// ALS interrupt high threshold, low byte.
pub const AIHTL: u8 = 0x06;
/// ALS interrupt high threshold, high byte.
pub const AIHTH: u8 = 0x07;
/// Proximity interrupt low threshold, low byte.
pub const PILTL: u8 = 0x08;
/// Proximity interrupt low threshold, high byte.
pub const PILTH: u8 = 0x09;
/// Proximity interrupt high threshold, low byte.
pub const PIHTL: u8 = 0x0A;
/// Proximity interrupt high threshold, high byte.
pub const PIHTH: u8 = 0x0B;
/// Interrupt persistence filters (`PPERS` / `APERS`).
pub const PERS: u8 = 0x0C;
/// Configuration register (`WLONG`).
pub const CONFIG: u8 = 0x0D;
/// Proximity pulse count and length.
pub const PPULSE: u8 = 0x0E;
/// Control register: LED drive, proximity diode / gain and ALS gain.
pub const CONTROL: u8 = 0x0F;
/// Device identification register.
pub const ID: u8 = 0x12;
/// Status register.
pub const STATUS: u8 = 0x13;
/// ALS Ch0 (visible + infrared) data, low byte.
pub const CH0DATAL: u8 = 0x14;
/// ALS Ch0 data, high byte.
pub const CH0DATAH: u8 = 0x15;
/// ALS Ch1 (infrared) data, low byte.
pub const CH1DATAL: u8 = 0x16;
/// ALS Ch1 data, high byte.
pub const CH1DATAH: u8 = 0x17;
/// Proximity data, low byte.
pub const PDATAL: u8 = 0x18;
/// Proximity data, high byte.
pub const PDATAH: u8 = 0x19;
/// Proximity offset register.
pub const POFFSET: u8 = 0x1E;

/// `ENABLE`: power on.
pub const EN_PON: u8 = 1 << 0;
/// `ENABLE`: ALS / ambient light engine.
pub const EN_AEN: u8 = 1 << 1;
/// `ENABLE`: proximity engine.
pub const EN_PEN: u8 = 1 << 2;
/// `ENABLE`: wait timer.
pub const EN_WEN: u8 = 1 << 3;
/// `ENABLE`: ALS interrupt.
pub const EN_AIEN: u8 = 1 << 4;
/// `ENABLE`: proximity interrupt.
pub const EN_PIEN: u8 = 1 << 5;
/// `ENABLE`: sleep after interrupt.
pub const EN_SAI: u8 = 1 << 6;
/// `ENABLE` bits that are actually stored (bit 7 is reserved).
pub const ENABLE_VALID_MASK: u8 = 0x7F;

/// `STATUS`: ALS data valid.
pub const STATUS_AVALID: u8 = 1 << 0;
/// `STATUS`: proximity data valid.
pub const STATUS_PVALID: u8 = 1 << 1;
/// `STATUS`: ALS interrupt.
pub const STATUS_AINT: u8 = 1 << 4;
/// `STATUS`: proximity interrupt.
pub const STATUS_PINT: u8 = 1 << 5;

/// Special command: clear the proximity interrupt.
pub const CLEAR_PROXIMITY_INT: u8 = CMD_SPECIAL | 0x05;
/// Special command: clear the ALS interrupt.
pub const CLEAR_ALS_INT: u8 = CMD_SPECIAL | 0x06;
/// Special command: clear all interrupts.
pub const CLEAR_ALL_INTS: u8 = CMD_SPECIAL | 0x07;

/// `CONTROL` bits that are stored.
pub const CONTROL_VALID_MASK: u8 = 0xFF;

/// Device identifier of an APDS-9930 (datasheet value).
pub const ID_APDS9930: u8 = 0x39;
/// Alternative identifier accepted by some drivers / reported by some
/// modules.
pub const ID_APDS9930_ALT_12: u8 = 0x12;

/// `true` if `id` is an identifier known to belong to an APDS-9930.
pub const fn is_known_id(id: u8) -> bool {
    matches!(id, ID_APDS9930 | ID_APDS9930_ALT_12)
}

/// Default ALS integration time (19 cycles, about 52 ms).
pub const ATIME_DEFAULT: u8 = 0xED;
/// Default proximity integration time (1 cycle, 2.73 ms).
pub const PTIME_DEFAULT: u8 = 0xFF;
/// No wait between cycles (the wait timer is disabled by default).
pub const WTIME_DEFAULT: u8 = 0xFF;
/// Proximity pulse configuration: 8 µs pulses, count 8.
pub const PPULSE_DEFAULT: u8 = 0x08;
/// 2 consecutive proximity and ALS measurements for an interrupt.
pub const PERS_DEFAULT: u8 = 0x22;
/// Default `CONTROL`: 100 mA LED drive, both proximity diodes, ×8
/// proximity gain, ×1 ALS gain.
pub const CONTROL_DEFAULT: u8 = 0x2C;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_ids() {
        assert!(is_known_id(0x39));
        assert!(is_known_id(0x12));
        assert!(!is_known_id(0x00));
        assert!(!is_known_id(0xFF));
    }

    #[test]
    fn enable_bits_do_not_overlap() {
        let all = [EN_PON, EN_AEN, EN_PEN, EN_WEN, EN_AIEN, EN_PIEN, EN_SAI];
        let mut acc = 0u8;
        for b in all {
            assert_eq!(acc & b, 0);
            acc |= b;
        }
        assert_eq!(acc, ENABLE_VALID_MASK);
    }

    #[test]
    fn command_bits_cover_the_register_space() {
        for reg in 0..=0x1F {
            assert_eq!(CMD_SINGLE | reg, 0x80 | reg);
            assert_eq!(CMD_AUTO_INCREMENT | reg, 0xA0 | reg);
        }
        assert_eq!(CMD_SPECIAL, 0xE0);
    }

    #[test]
    fn default_control_matches_settings_default() {
        assert_eq!(
            crate::settings::Settings::DEFAULT.to_byte(),
            CONTROL_DEFAULT
        );
    }
}
