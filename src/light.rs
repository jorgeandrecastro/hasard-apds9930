//! Ambient light measurement type.

/// One ALS measurement: Ch0 (visible + infrared) and Ch1 (infrared only).
///
/// The APDS-9930 has no color channels. Convert these counts to lux in the
/// application if needed: the coefficients depend on the gain, integration
/// time and the glass in front of the sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct LightData {
    /// Channel 0: visible plus infrared light.
    pub clear: u16,
    /// Channel 1: infrared only.
    pub ir: u16,
}

impl LightData {
    /// Decodes the four ALS data registers starting at `CH0DATAL`
    /// (clear, then infrared, little-endian).
    pub const fn from_registers(raw: [u8; 4]) -> Self {
        Self {
            clear: u16::from_le_bytes([raw[0], raw[1]]),
            ir: u16::from_le_bytes([raw[2], raw[3]]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_little_endian_channels() {
        let d = LightData::from_registers([0x34, 0x12, 0x01, 0x00]);
        assert_eq!(d.clear, 0x1234);
        assert_eq!(d.ir, 1);
        assert_eq!(LightData::from_registers([0; 4]), LightData::default());
    }
}
