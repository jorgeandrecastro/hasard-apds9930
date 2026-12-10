//! I²C driver: ambient light, proximity, thresholds and configuration.

use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::i2c::I2c;

use crate::config::Config;
use crate::error::Error;
use crate::light::LightData;
use crate::register;
use crate::settings::{IntegrationTime, Settings};
use crate::status::Status;

/// Time the proximity engine needs for its first measurement, in µs.
const PROXIMITY_WARMUP_US: u32 = 12_000;

/// Async APDS-9930 driver.
///
/// Generic over an [`I2c`] bus and a [`DelayNs`] provider. With a time
/// backend feature enabled, `Apds9930::new_with_timer` needs no delay
/// argument. The sensor has a fixed I²C address (`0x39`).
#[derive(Debug)]
pub struct Apds9930<I2C, D> {
    i2c: I2C,
    delay: D,
    config: Config,
    als_integration: IntegrationTime,
    prox_integration: IntegrationTime,
}

#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
impl<I2C: I2c> Apds9930<I2C, crate::delay::TimerDelay> {
    /// Creates a driver that waits with the selected time backend
    /// (`hasard-time` or `embassy-time`).
    pub fn new_with_timer(i2c: I2C) -> Self {
        Self::new(i2c, crate::delay::TimerDelay)
    }
}

impl<I2C, D> Apds9930<I2C, D>
where
    I2C: I2c,
    D: DelayNs,
{
    /// Creates a driver with the default [`Config`]. No bus traffic happens
    /// here; call [`init`](Self::init).
    pub fn new(i2c: I2C, delay: D) -> Self {
        Self {
            i2c,
            delay,
            config: Config::DEFAULT,
            als_integration: IntegrationTime::DEFAULT,
            prox_integration: IntegrationTime::from_register(register::PTIME_DEFAULT),
        }
    }

    /// Uses another [`Config`].
    #[must_use]
    pub fn with_config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Active driver configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// ALS integration time currently applied.
    pub fn als_integration_time(&self) -> IntegrationTime {
        self.als_integration
    }

    /// Proximity integration time currently applied.
    pub fn proximity_integration_time(&self) -> IntegrationTime {
        self.prox_integration
    }

    /// Reads the raw `ID` register.
    pub async fn read_id(&mut self) -> Result<u8, Error<I2C::Error>> {
        Ok(self.read_reg::<1>(register::ID).await?[0])
    }

    /// Probes the device, switches every engine off, applies the driver
    /// defaults (integration times, [`Settings::DEFAULT`], persistence and
    /// proximity pulse configuration) and powers the sensor on. Engines are
    /// then started with [`enable_light`](Self::enable_light) and
    /// [`enable_proximity`](Self::enable_proximity).
    ///
    /// # Errors
    ///
    /// [`Error::DeviceNotFound`] if probing is enabled and the `ID` register
    /// does not hold a known APDS-9930 identifier.
    pub async fn init(&mut self) -> Result<(), Error<I2C::Error>> {
        if self.config.probe_on_init && !register::is_known_id(self.read_id().await?) {
            return Err(Error::DeviceNotFound);
        }

        self.write_checked(register::ENABLE, 0x00, register::ENABLE_VALID_MASK)
            .await?;

        self.als_integration = IntegrationTime::DEFAULT;
        self.prox_integration = IntegrationTime::from_register(register::PTIME_DEFAULT);
        self.write_checked(register::ATIME, self.als_integration.to_register(), 0xFF)
            .await?;
        self.write_checked(register::PTIME, self.prox_integration.to_register(), 0xFF)
            .await?;
        self.write_checked(register::WTIME, register::WTIME_DEFAULT, 0xFF)
            .await?;
        self.write_checked(register::PPULSE, register::PPULSE_DEFAULT, 0xFF)
            .await?;
        self.write_checked(register::PERS, register::PERS_DEFAULT, 0xFF)
            .await?;
        self.write_raw(register::CONFIG, 0x00).await?;
        self.write_raw(register::POFFSET, 0x00).await?;
        self.set_settings(Settings::DEFAULT).await?;

        self.modify_enable(register::EN_PON, 0).await?;
        self.delay.delay_ms(self.config.wakeup_delay_ms).await;
        Ok(())
    }

    // --- Engines ---

    /// Starts the ALS / ambient light engine and waits for the first
    /// integration to complete.
    pub async fn enable_light(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(register::EN_PON | register::EN_AEN, 0)
            .await?;
        self.delay.delay_us(self.als_integration.micros()).await;
        Ok(())
    }

    /// Stops the ALS / ambient light engine.
    pub async fn disable_light(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(0, register::EN_AEN).await
    }

    /// Starts the proximity engine and waits for the first measurement.
    pub async fn enable_proximity(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(register::EN_PON | register::EN_PEN, 0)
            .await?;
        let wait = PROXIMITY_WARMUP_US.max(self.prox_integration.micros());
        self.delay.delay_us(wait).await;
        Ok(())
    }

    /// Stops the proximity engine.
    pub async fn disable_proximity(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(0, register::EN_PEN).await
    }

    /// Switches every engine and the oscillator off (lowest power).
    pub async fn shutdown(&mut self) -> Result<(), Error<I2C::Error>> {
        self.write_checked(register::ENABLE, 0x00, register::ENABLE_VALID_MASK)
            .await
    }

    /// Powers the sensor back on and waits for the wake-up time. Engines
    /// must be started again.
    pub async fn wake(&mut self) -> Result<(), Error<I2C::Error>> {
        self.modify_enable(register::EN_PON, 0).await?;
        self.delay.delay_ms(self.config.wakeup_delay_ms).await;
        Ok(())
    }

    // --- Settings ---

    /// Reads the `CONTROL` register.
    pub async fn settings(&mut self) -> Result<Settings, Error<I2C::Error>> {
        let raw = self.read_reg::<1>(register::CONTROL).await?[0];
        Ok(Settings::from_byte(raw))
    }

    /// Writes the `CONTROL` register (verified if enabled in [`Config`]).
    pub async fn set_settings(&mut self, settings: Settings) -> Result<(), Error<I2C::Error>> {
        self.write_checked(
            register::CONTROL,
            settings.to_byte(),
            register::CONTROL_VALID_MASK,
        )
        .await
    }

    /// Sets the ALS integration time.
    pub async fn set_integration_time(
        &mut self,
        time: IntegrationTime,
    ) -> Result<(), Error<I2C::Error>> {
        self.write_checked(register::ATIME, time.to_register(), 0xFF)
            .await?;
        self.als_integration = time;
        Ok(())
    }

    /// Sets the proximity integration time.
    pub async fn set_proximity_integration_time(
        &mut self,
        time: IntegrationTime,
    ) -> Result<(), Error<I2C::Error>> {
        self.write_checked(register::PTIME, time.to_register(), 0xFF)
            .await?;
        self.prox_integration = time;
        Ok(())
    }

    // --- Measurements ---

    /// Reads and decodes the `STATUS` register.
    pub async fn status(&mut self) -> Result<Status, Error<I2C::Error>> {
        let raw = self.read_reg::<1>(register::STATUS).await?[0];
        Ok(Status::from_byte(raw))
    }

    /// Reads the Ch0 (visible + infrared) and Ch1 (infrared) channels in one
    /// transaction.
    ///
    /// # Errors
    ///
    /// [`Error::NotReady`] if no new ALS measurement is available.
    pub async fn light(&mut self) -> Result<LightData, Error<I2C::Error>> {
        if !self.status().await?.light_valid {
            return Err(Error::NotReady);
        }
        let raw = self.read_reg::<4>(register::CH0DATAL).await?;
        Ok(LightData::from_registers(raw))
    }

    /// Reads the proximity (0 = far, larger values = closer).
    ///
    /// # Errors
    ///
    /// [`Error::NotReady`] if no new proximity measurement is available.
    pub async fn proximity(&mut self) -> Result<u16, Error<I2C::Error>> {
        if !self.status().await?.proximity_valid {
            return Err(Error::NotReady);
        }
        let raw = self.read_reg::<2>(register::PDATAL).await?;
        Ok(u16::from_le_bytes([raw[0], raw[1]]))
    }

    // --- Thresholds and interrupts ---

    /// Reads the ALS interrupt thresholds as `(low, high)`.
    pub async fn light_thresholds(&mut self) -> Result<(u16, u16), Error<I2C::Error>> {
        let raw = self.read_reg::<4>(register::AILTL).await?;
        Ok((
            u16::from_le_bytes([raw[0], raw[1]]),
            u16::from_le_bytes([raw[2], raw[3]]),
        ))
    }

    /// Sets the ALS interrupt thresholds.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidThresholds`] if `low >= high`.
    pub async fn set_light_thresholds(
        &mut self,
        low: u16,
        high: u16,
    ) -> Result<(), Error<I2C::Error>> {
        if low >= high {
            return Err(Error::InvalidThresholds);
        }
        let low = low.to_le_bytes();
        let high = high.to_le_bytes();
        self.write_checked(register::AILTL, low[0], 0xFF).await?;
        self.write_checked(register::AILTH, low[1], 0xFF).await?;
        self.write_checked(register::AIHTL, high[0], 0xFF).await?;
        self.write_checked(register::AIHTH, high[1], 0xFF).await
    }

    /// Reads the proximity interrupt thresholds as `(low, high)`.
    pub async fn proximity_thresholds(&mut self) -> Result<(u16, u16), Error<I2C::Error>> {
        let raw = self.read_reg::<4>(register::PILTL).await?;
        Ok((
            u16::from_le_bytes([raw[0], raw[1]]),
            u16::from_le_bytes([raw[2], raw[3]]),
        ))
    }

    /// Sets the proximity interrupt thresholds.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidThresholds`] if `low >= high`.
    pub async fn set_proximity_thresholds(
        &mut self,
        low: u16,
        high: u16,
    ) -> Result<(), Error<I2C::Error>> {
        if low >= high {
            return Err(Error::InvalidThresholds);
        }
        let low = low.to_le_bytes();
        let high = high.to_le_bytes();
        self.write_checked(register::PILTL, low[0], 0xFF).await?;
        self.write_checked(register::PILTH, low[1], 0xFF).await?;
        self.write_checked(register::PIHTL, high[0], 0xFF).await?;
        self.write_checked(register::PIHTH, high[1], 0xFF).await
    }

    /// Enables or disables the ALS interrupt on `INT`.
    pub async fn set_light_interrupt(&mut self, enabled: bool) -> Result<(), Error<I2C::Error>> {
        self.set_enable_bit(register::EN_AIEN, enabled).await
    }

    /// Enables or disables the proximity interrupt on `INT`.
    pub async fn set_proximity_interrupt(
        &mut self,
        enabled: bool,
    ) -> Result<(), Error<I2C::Error>> {
        self.set_enable_bit(register::EN_PIEN, enabled).await
    }

    /// Clears a pending ALS interrupt.
    pub async fn clear_light_interrupt(&mut self) -> Result<(), Error<I2C::Error>> {
        self.write_command(register::CLEAR_ALS_INT).await
    }

    /// Clears a pending proximity interrupt.
    pub async fn clear_proximity_interrupt(&mut self) -> Result<(), Error<I2C::Error>> {
        self.write_command(register::CLEAR_PROXIMITY_INT).await
    }

    /// Clears every pending interrupt.
    pub async fn clear_interrupts(&mut self) -> Result<(), Error<I2C::Error>> {
        self.write_command(register::CLEAR_ALL_INTS).await
    }

    /// Consumes the driver and gives back the I²C bus and the delay.
    pub fn release(self) -> (I2C, D) {
        (self.i2c, self.delay)
    }

    // --- Internals ---

    async fn read_reg<const N: usize>(&mut self, reg: u8) -> Result<[u8; N], Error<I2C::Error>> {
        let mut buf = [0u8; N];
        self.i2c
            .write_read(
                register::ADDRESS,
                &[register::CMD_AUTO_INCREMENT | reg],
                &mut buf,
            )
            .await
            .map_err(Error::I2c)?;
        Ok(buf)
    }

    async fn write_raw(&mut self, reg: u8, value: u8) -> Result<(), Error<I2C::Error>> {
        self.i2c
            .write(register::ADDRESS, &[register::CMD_SINGLE | reg, value])
            .await
            .map_err(Error::I2c)
    }

    /// Sends a special-function command (a command byte with no data).
    async fn write_command(&mut self, command: u8) -> Result<(), Error<I2C::Error>> {
        self.i2c
            .write(register::ADDRESS, &[command])
            .await
            .map_err(Error::I2c)
    }

    /// Writes a register and, if enabled, reads it back and compares the
    /// bits selected by `mask`.
    async fn write_checked(
        &mut self,
        reg: u8,
        value: u8,
        mask: u8,
    ) -> Result<(), Error<I2C::Error>> {
        self.write_raw(reg, value).await?;
        if self.config.verify_writes {
            let back = self.read_reg::<1>(reg).await?[0];
            if back & mask != value & mask {
                return Err(Error::VerifyFailed);
            }
        }
        Ok(())
    }

    /// Read-modify-write of `ENABLE`: sets the bits of `set`, then clears
    /// the bits of `clear`.
    async fn modify_enable(&mut self, set: u8, clear: u8) -> Result<(), Error<I2C::Error>> {
        let cur = self.read_reg::<1>(register::ENABLE).await?[0];
        let new = (cur | set) & !clear;
        self.write_checked(register::ENABLE, new, register::ENABLE_VALID_MASK)
            .await
    }

    async fn set_enable_bit(&mut self, bit: u8, on: bool) -> Result<(), Error<I2C::Error>> {
        if on {
            self.modify_enable(bit, 0).await
        } else {
            self.modify_enable(0, bit).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::register::*;
    use crate::settings::{AlsGain, LedDrive, ProxDiode, ProxGain};
    use crate::test_util::{BusError, MockApds9930, RecDelay, block_on};

    fn driver(mock: MockApds9930) -> Apds9930<MockApds9930, RecDelay> {
        Apds9930::new(mock, RecDelay::default())
    }

    #[test]
    fn init_applies_defaults_and_waits() {
        let mut s = driver(MockApds9930::default());
        block_on(s.init()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON);
        assert_eq!(i2c.reg(ATIME), ATIME_DEFAULT);
        assert_eq!(i2c.reg(PTIME), PTIME_DEFAULT);
        assert_eq!(i2c.reg(WTIME), WTIME_DEFAULT);
        assert_eq!(i2c.reg(PPULSE), PPULSE_DEFAULT);
        assert_eq!(i2c.reg(PERS), PERS_DEFAULT);
        assert_eq!(i2c.reg(CONFIG), 0x00);
        assert_eq!(i2c.reg(POFFSET), 0x00);
        assert_eq!(i2c.reg(CONTROL), CONTROL_DEFAULT);
        assert_eq!(d.total_ms(), 10);
    }

    #[test]
    fn init_detects_missing_device() {
        let mut m = MockApds9930::default();
        m.regs[ID as usize] = 0x00;
        let mut s = driver(m);
        assert_eq!(block_on(s.init()), Err(Error::DeviceNotFound));
        let (i2c, _) = s.release();
        assert!(i2c.writes.is_empty());
    }

    #[test]
    fn init_accepts_alternative_id() {
        let mut m = MockApds9930::default();
        m.regs[ID as usize] = ID_APDS9930_ALT_12;
        let mut s = driver(m);
        assert!(block_on(s.init()).is_ok());
    }

    #[test]
    fn probe_can_be_disabled() {
        let mut m = MockApds9930::default();
        m.regs[ID as usize] = 0x00;
        let mut s = driver(m).with_config(Config::DEFAULT.with_probe_on_init(false));
        assert!(block_on(s.init()).is_ok());
    }

    #[test]
    fn read_id_returns_raw_value() {
        let mut s = driver(MockApds9930::default());
        assert_eq!(block_on(s.read_id()), Ok(ID_APDS9930));
    }

    #[test]
    fn write_verification_catches_ignored_writes() {
        let mut m = MockApds9930::default();
        m.ignore_writes = true;
        let mut s = driver(m);
        assert_eq!(block_on(s.enable_light()), Err(Error::VerifyFailed));

        let mut m = MockApds9930::default();
        m.ignore_writes = true;
        let mut s = driver(m).with_config(Config::DEFAULT.with_verify_writes(false));
        assert!(block_on(s.enable_light()).is_ok());
    }

    #[test]
    fn enable_light_waits_for_integration() {
        let mut s = driver(MockApds9930::default());
        block_on(s.enable_light()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON | EN_AEN);
        assert_eq!(d.total_ms(), 51);
    }

    #[test]
    fn integration_time_changes_the_wait() {
        let mut s = driver(MockApds9930::default());
        let t = IntegrationTime::from_cycles(10).unwrap();
        block_on(s.set_integration_time(t)).unwrap();
        assert_eq!(s.als_integration_time(), t);
        block_on(s.enable_light()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ATIME), 246);
        assert_eq!(d.total_ms(), 27);
    }

    #[test]
    fn proximity_integration_time_changes_the_wait() {
        let mut s = driver(MockApds9930::default());
        let t = IntegrationTime::from_cycles(8).unwrap();
        block_on(s.set_proximity_integration_time(t)).unwrap();
        assert_eq!(s.proximity_integration_time(), t);
        block_on(s.enable_proximity()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(PTIME), 248);
        assert_eq!(d.total_ms(), 21);
    }

    #[test]
    fn proximity_waits_for_the_minimum_warmup() {
        let mut s = driver(MockApds9930::default());
        block_on(s.enable_proximity()).unwrap();
        let (_, d) = s.release();
        assert_eq!(d.total_ms(), 12);
    }

    #[test]
    fn engines_preserve_other_enable_bits() {
        let mut m = MockApds9930::default();
        m.regs[ENABLE as usize] = EN_PON | EN_PIEN;
        let mut s = driver(m);
        block_on(s.enable_proximity()).unwrap();
        block_on(s.enable_light()).unwrap();
        block_on(s.disable_proximity()).unwrap();
        block_on(s.disable_light()).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON | EN_PIEN);
    }

    #[test]
    fn shutdown_and_wake() {
        let mut m = MockApds9930::default();
        m.regs[ENABLE as usize] = EN_PON | EN_AEN | EN_PEN;
        let mut s = driver(m);
        block_on(s.shutdown()).unwrap();
        block_on(s.wake()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PON);
        assert_eq!(d.total_ms(), 10);
    }

    #[test]
    fn light_reads_both_channels() {
        let mut m = MockApds9930::default();
        m.regs[CH0DATAL as usize..CH0DATAL as usize + 4].copy_from_slice(&[0xE8, 0x03, 0x10, 0x00]);
        let mut s = driver(m);
        let l = block_on(s.light()).unwrap();
        assert_eq!((l.clear, l.ir), (1000, 16));
    }

    #[test]
    fn light_and_proximity_report_not_ready() {
        let mut m = MockApds9930::default();
        m.regs[STATUS as usize] = 0x00;
        let mut s = driver(m);
        assert_eq!(block_on(s.light()), Err(Error::NotReady));
        assert_eq!(block_on(s.proximity()), Err(Error::NotReady));
    }

    #[test]
    fn proximity_reads_16_bit_value() {
        let mut m = MockApds9930::default();
        m.regs[PDATAL as usize] = 0x2C;
        m.regs[PDATAH as usize] = 0x01;
        let mut s = driver(m);
        assert_eq!(block_on(s.proximity()), Ok(300));
    }

    #[test]
    fn status_is_decoded() {
        let mut m = MockApds9930::default();
        m.regs[STATUS as usize] = STATUS_AVALID | STATUS_PINT;
        let mut s = driver(m);
        let st = block_on(s.status()).unwrap();
        assert!(st.light_valid && st.proximity_interrupt);
        assert!(!st.proximity_valid);
        assert!(!st.light_interrupt);
    }

    #[test]
    fn settings_roundtrip() {
        let mut s = driver(MockApds9930::default());
        let cfg = Settings::DEFAULT
            .with_als_gain(AlsGain::X16)
            .with_led_drive(LedDrive::Ma50)
            .with_prox_diode(ProxDiode::Ch1)
            .with_prox_gain(ProxGain::X4);
        block_on(s.set_settings(cfg)).unwrap();
        assert_eq!(block_on(s.settings()), Ok(cfg));
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(CONTROL), 0x5A);
    }

    #[test]
    fn light_thresholds_roundtrip_and_validation() {
        let mut s = driver(MockApds9930::default());
        block_on(s.set_light_thresholds(10, 60_000)).unwrap();
        assert_eq!(block_on(s.light_thresholds()), Ok((10, 60_000)));
        assert_eq!(
            block_on(s.set_light_thresholds(50, 50)),
            Err(Error::InvalidThresholds)
        );
        let (i2c, _) = s.release();
        assert_eq!((i2c.reg(AILTL), i2c.reg(AILTH)), (10, 0));
        assert_eq!((i2c.reg(AIHTL), i2c.reg(AIHTH)), (0x60, 0xEA));
    }

    #[test]
    fn proximity_thresholds_roundtrip_and_validation() {
        let mut s = driver(MockApds9930::default());
        block_on(s.set_proximity_thresholds(20, 500)).unwrap();
        assert_eq!(block_on(s.proximity_thresholds()), Ok((20, 500)));
        assert_eq!(
            block_on(s.set_proximity_thresholds(80, 20)),
            Err(Error::InvalidThresholds)
        );
        let (i2c, _) = s.release();
        assert_eq!((i2c.reg(PILTL), i2c.reg(PILTH)), (20, 0));
        assert_eq!((i2c.reg(PIHTL), i2c.reg(PIHTH)), (0xF4, 0x01));
    }

    #[test]
    fn interrupts_toggle_and_clear() {
        let mut m = MockApds9930::default();
        m.regs[STATUS as usize] = STATUS_AINT | STATUS_PINT | STATUS_AVALID;
        let mut s = driver(m);
        block_on(s.set_proximity_interrupt(true)).unwrap();
        block_on(s.set_light_interrupt(true)).unwrap();
        block_on(s.set_light_interrupt(false)).unwrap();
        block_on(s.clear_light_interrupt()).unwrap();
        block_on(s.clear_proximity_interrupt()).unwrap();
        block_on(s.clear_interrupts()).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.reg(ENABLE), EN_PIEN);
        assert_eq!(i2c.commands, 3);
        assert_eq!(i2c.reg(STATUS), STATUS_AVALID);
    }

    #[test]
    fn bus_errors_are_propagated() {
        let mut s = driver(MockApds9930::default().fail_on_op(1));
        assert_eq!(block_on(s.status()), Err(Error::I2c(BusError)));
    }

    #[test]
    fn custom_config_is_kept() {
        let s =
            driver(MockApds9930::default()).with_config(Config::DEFAULT.with_wakeup_delay_ms(25));
        assert_eq!(s.config().wakeup_delay_ms, 25);
    }
}
