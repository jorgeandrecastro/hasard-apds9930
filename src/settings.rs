//! Control register and integration time settings.

/// Gain of the ALS (ambient light) engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum AlsGain {
    /// ×1
    X1 = 0,
    /// ×8
    X8 = 1,
    /// ×16
    X16 = 2,
    /// ×120
    X120 = 3,
}

impl AlsGain {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => AlsGain::X1,
            1 => AlsGain::X8,
            2 => AlsGain::X16,
            _ => AlsGain::X120,
        }
    }
}

/// Gain of the proximity engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ProxGain {
    /// ×1
    X1 = 0,
    /// ×2
    X2 = 1,
    /// ×4
    X4 = 2,
    /// ×8
    X8 = 3,
}

impl ProxGain {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => ProxGain::X1,
            1 => ProxGain::X2,
            2 => ProxGain::X4,
            _ => ProxGain::X8,
        }
    }
}

/// Drive current of the infrared LED.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum LedDrive {
    /// 100 mA
    Ma100 = 0,
    /// 50 mA
    Ma50 = 1,
    /// 25 mA
    Ma25 = 2,
    /// 12.5 mA
    Ma12_5 = 3,
}

impl LedDrive {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => LedDrive::Ma100,
            1 => LedDrive::Ma50,
            2 => LedDrive::Ma25,
            _ => LedDrive::Ma12_5,
        }
    }
}

/// Photodiode used by the proximity engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ProxDiode {
    /// Channel 0 (visible + infrared).
    Ch0 = 0,
    /// Channel 1 (infrared).
    Ch1 = 1,
    /// Both channels.
    Both = 2,
}

impl ProxDiode {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => ProxDiode::Ch0,
            1 => ProxDiode::Ch1,
            _ => ProxDiode::Both,
        }
    }
}

/// Decoded `CONTROL` register: LED drive, proximity diode, proximity gain
/// and ALS gain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Settings {
    /// Infrared LED drive current.
    pub led_drive: LedDrive,
    /// Photodiode used by the proximity engine.
    pub prox_diode: ProxDiode,
    /// Proximity gain.
    pub prox_gain: ProxGain,
    /// ALS gain.
    pub als_gain: AlsGain,
}

impl Settings {
    /// Driver defaults: 100 mA, both proximity diodes, ×8 proximity gain,
    /// ×1 ALS gain.
    pub const DEFAULT: Self = Self {
        led_drive: LedDrive::Ma100,
        prox_diode: ProxDiode::Both,
        prox_gain: ProxGain::X8,
        als_gain: AlsGain::X1,
    };

    /// Decodes a `CONTROL` register value (reserved bits ignored).
    pub const fn from_byte(byte: u8) -> Self {
        Self {
            led_drive: LedDrive::from_bits(byte >> 6),
            prox_diode: ProxDiode::from_bits(byte >> 4),
            prox_gain: ProxGain::from_bits(byte >> 2),
            als_gain: AlsGain::from_bits(byte),
        }
    }

    /// Encodes the settings as a `CONTROL` register value.
    pub const fn to_byte(&self) -> u8 {
        ((self.led_drive as u8) << 6)
            | ((self.prox_diode as u8) << 4)
            | ((self.prox_gain as u8) << 2)
            | (self.als_gain as u8)
    }

    /// Returns a copy with another LED drive current.
    #[must_use]
    pub const fn with_led_drive(mut self, drive: LedDrive) -> Self {
        self.led_drive = drive;
        self
    }

    /// Returns a copy with another proximity photodiode.
    #[must_use]
    pub const fn with_prox_diode(mut self, diode: ProxDiode) -> Self {
        self.prox_diode = diode;
        self
    }

    /// Returns a copy with another proximity gain.
    #[must_use]
    pub const fn with_prox_gain(mut self, gain: ProxGain) -> Self {
        self.prox_gain = gain;
        self
    }

    /// Returns a copy with another ALS gain.
    #[must_use]
    pub const fn with_als_gain(mut self, gain: AlsGain) -> Self {
        self.als_gain = gain;
        self
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// ADC integration time, stored as the `ATIME` / `PTIME` register value
/// (`256 - cycles`, one cycle lasts 2.73 ms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct IntegrationTime(u8);

impl IntegrationTime {
    /// 19 cycles, about 52 ms (ALS default).
    pub const DEFAULT: Self = Self(crate::register::ATIME_DEFAULT);
    /// Shortest integration: 1 cycle, 2.73 ms.
    pub const MIN: Self = Self(0xFF);
    /// Longest integration: 256 cycles, about 699 ms.
    pub const MAX: Self = Self(0x00);

    /// Builds the integration time from a number of cycles (`1..=256`).
    pub const fn from_cycles(cycles: u16) -> Option<Self> {
        if cycles >= 1 && cycles <= 256 {
            Some(Self((256 - cycles) as u8))
        } else {
            None
        }
    }

    /// Builds the integration time from a raw `ATIME` / `PTIME` value.
    pub const fn from_register(raw: u8) -> Self {
        Self(raw)
    }

    /// Raw `ATIME` / `PTIME` register value.
    pub const fn to_register(&self) -> u8 {
        self.0
    }

    /// Number of integration cycles (`1..=256`).
    pub const fn cycles(&self) -> u16 {
        256 - self.0 as u16
    }

    /// Integration duration in microseconds (2.73 ms per cycle).
    pub const fn micros(&self) -> u32 {
        self.cycles() as u32 * 2_730
    }
}

impl Default for IntegrationTime {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_control_value() {
        assert_eq!(Settings::DEFAULT.to_byte(), 0x2C);
        assert_eq!(Settings::from_byte(0x2C), Settings::DEFAULT);
        assert_eq!(Settings::from_byte(0x2C), Settings::default());
    }

    #[test]
    fn control_encodes_every_field() {
        let s = Settings::DEFAULT
            .with_led_drive(LedDrive::Ma12_5)
            .with_prox_diode(ProxDiode::Ch1)
            .with_prox_gain(ProxGain::X2)
            .with_als_gain(AlsGain::X120);
        assert_eq!(s.to_byte(), 0b1101_0111);
        assert_eq!(Settings::from_byte(0b1101_0111), s);
    }

    #[test]
    fn control_decodes_known_values() {
        assert_eq!(
            Settings::from_byte(0x00),
            Settings {
                led_drive: LedDrive::Ma100,
                prox_diode: ProxDiode::Ch0,
                prox_gain: ProxGain::X1,
                als_gain: AlsGain::X1,
            }
        );
        assert_eq!(Settings::from_byte(0xC0).led_drive, LedDrive::Ma12_5);
        assert_eq!(Settings::from_byte(0x30).prox_diode, ProxDiode::Both);
        assert_eq!(Settings::from_byte(0x0C).prox_gain, ProxGain::X8);
        assert_eq!(Settings::from_byte(0x03).als_gain, AlsGain::X120);
    }

    #[test]
    fn reserved_proximity_diode_decodes_as_both() {
        assert_eq!(Settings::from_byte(0b0011_0000).prox_diode, ProxDiode::Both);
    }

    #[test]
    fn control_mask_is_full_byte() {
        assert_eq!(crate::register::CONTROL_VALID_MASK, 0xFF);
    }

    #[test]
    fn integration_time_conversions() {
        assert_eq!(IntegrationTime::from_cycles(1), Some(IntegrationTime::MIN));
        assert_eq!(
            IntegrationTime::from_cycles(256),
            Some(IntegrationTime::MAX)
        );
        assert_eq!(IntegrationTime::from_cycles(0), None);
        assert_eq!(IntegrationTime::from_cycles(257), None);
        assert_eq!(IntegrationTime::DEFAULT.cycles(), 19);
        assert_eq!(IntegrationTime::DEFAULT.micros(), 51_870);
        assert_eq!(IntegrationTime::DEFAULT.to_register(), 0xED);
        assert_eq!(IntegrationTime::MIN.micros(), 2_730);
        assert_eq!(IntegrationTime::from_register(0xC0).cycles(), 64);
    }
}
