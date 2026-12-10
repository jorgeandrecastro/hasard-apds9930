//! # hasard-apds9930
//!
//! Asynchronous `no_std` driver for the APDS-9930 ambient light and proximity
//! sensor over I²C, part of the
//! [Hasard](https://github.com/jorgeandrecastro/Hasard) ecosystem.
//!
//! Select one of two mutually exclusive backends:
//!
//! - `riscv` (default): Hasard async time dependencies for RISC-V.
//! - `arm`: Embassy time dependencies for ARM/Cortex-M.
//!
//! For Embassy, disable default features and select `arm`:
//!
//! ```toml
//! hasard-apds9930 = { version = "0.1", default-features = false, features = ["arm"] }
//! ```
//!
//! Do not enable features from both backend families, including their
//! individual `time-*` features. The application must provide the selected
//! framework's time driver. Without any backend feature, the driver still
//! works with your own [`DelayNs`](embedded_hal_async::delay::DelayNs).
//!
//! The crate is organized into independent layers:
//!
//! | Module          | Role                                                          |
//! | --------------- | ------------------------------------------------------------- |
//! | [`register`]    | Register map, bit masks and known device identifiers          |
//! | [`config`]      | Driver timing and safety options ([`Config`])                 |
//! | [`settings`]    | `CONTROL` register and integration time                       |
//! | [`status`]      | Decoded `STATUS` register ([`Status`])                        |
//! | [`light`]       | [`LightData`]: clear and infrared channels                    |
//! | [`error`]       | [`Error`] type                                                |
//! | [`driver`]      | [`Apds9930`]: init, light, proximity, thresholds, interrupts  |
//!
//! ## Error handling
//!
//! | Variant                    | Meaning                                          |
//! | -------------------------- | ------------------------------------------------ |
//! | [`Error::I2c`]             | Bus failure (NACK, arbitration, ...)             |
//! | [`Error::DeviceNotFound`]  | `ID` register is not an APDS-9930 identifier     |
//! | [`Error::NotReady`]        | No new measurement available yet                 |
//! | [`Error::InvalidThresholds`] | Low threshold not below the high one           |
//! | [`Error::VerifyFailed`]    | Register read-back differs from what was written |
//!
//! ## Example
//!
//! ```ignore
//! use embedded_hal_async::i2c::I2c;
//! use hasard_apds9930::Apds9930;
//!
//! async fn run<I: I2c>(i2c: I) -> Result<(), hasard_apds9930::Error<I::Error>> {
//!     let mut sensor = Apds9930::new_with_timer(i2c);
//!     sensor.init().await?;
//!
//!     // Ambient light: Ch0 (visible + IR) and Ch1 (IR only)
//!     sensor.enable_light().await?;
//!     let light = sensor.light().await?;
//!     let _ = (light.clear, light.ir);
//!
//!     // Proximity: 0 = far, larger values = closer
//!     sensor.enable_proximity().await?;
//!     let _near = sensor.proximity().await?;
//!     Ok(())
//! }
//! ```
//!
//! ## Notes
//!
//! - The APDS-9930 has a fixed I²C address (`0x39`).
//! - It measures ambient light (clear + infrared channels) and proximity;
//!   unlike the APDS-9960 it has no RGB color channels and no gesture engine.
//! - Many modules sold as "APDS-9960" actually contain an APDS-9930 and
//!   report the identifier `0x39` at the same address.
//! - The `VL` pin powers the infrared LED and must be tied to 3.3 V.
//! - `INT` is an open-drain output: read it with your HAL's GPIO and add a
//!   pull-up if your board has none.

#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(all(feature = "time-riscv", feature = "time-arm"))]
compile_error!(
    "the `riscv` and `arm` backends are mutually exclusive: enable features from one family only"
);

pub mod config;
pub mod driver;
pub mod error;
pub mod light;
pub mod register;
pub mod settings;
pub mod status;

#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
pub mod delay;

#[cfg(test)]
mod test_util;

pub use config::Config;
#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
pub use delay::TimerDelay;
pub use driver::Apds9930;
pub use error::Error;
pub use light::LightData;
pub use settings::{AlsGain, IntegrationTime, LedDrive, ProxDiode, ProxGain, Settings};
pub use status::Status;
