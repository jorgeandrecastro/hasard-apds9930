# hasard-apds9930

[![Crates.io](https://img.shields.io/crates/v/hasard-apds9930.svg)](https://crates.io/crates/hasard-apds9930)
[![Docs.rs](https://img.shields.io/docsrs/hasard-apds9930)](https://docs.rs/hasard-apds9930)
[![CI](https://github.com/jorgeandrecastro/hasard-apds9930/actions/workflows/ci.yml/badge.svg)](https://github.com/jorgeandrecastro/hasard-apds9930/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![No Std](https://img.shields.io/badge/no__std-compatible-green.svg)](https://docs.rs/hasard-apds9930)
[![GitHub](https://img.shields.io/badge/GitHub-jorgeandrecastro-181717?logo=github)](https://github.com/jorgeandrecastro/hasard-apds9930)

Asynchronous `no_std` driver for the **APDS-9930** ambient light and proximity
sensor over I²C, part of the
[Hasard](https://github.com/jorgeandrecastro/Hasard) ecosystem.

> The APDS-9930 is not an APDS-9960: it has no RGB color channels and no
> gesture engine. Many modules sold as "APDS-9960" actually contain an
> APDS-9930 and report the identifier `0x39`; use
> [`hasard-apds9960`](https://crates.io/crates/hasard-apds9960) only with a
> genuine APDS-9960.

## Features

- Async API on `embedded-hal-async` 1.0, zero allocation, zero `unsafe`
- Ambient light: 16-bit Ch0 (visible + infrared) and Ch1 (infrared only) in a
  single I²C transaction
- Proximity: 16-bit reading, interrupt thresholds with ordering validation
- Typed configuration: LED drive, proximity diode / gain, ALS gain
- Separate ALS and proximity integration times
- Interrupts on `INT`: ALS and proximity enables, individual and global clears
- Safety: device probing at init, optional read-back verification of every
  register write, `NotReady` instead of stale data
- Optional `defmt` support

## Backends

Select one of two mutually exclusive backends:

| Backend | Cargo configuration                                   | Time crate     |
|---------|-------------------------------------------------------|----------------|
| `riscv` | default                                               | `hasard-time`  |
| `arm`   | `default-features = false, features = ["arm"]`        | `embassy-time` |
| none    | `default-features = false` (bring your own `DelayNs`) | -              |

Do not enable features from both backend families, including their individual
`time-*` features. The application must provide the selected framework's time
driver.

## Installation

```toml
# RISC-V / Hasard
hasard-apds9930 = "0.1"

# ARM / Embassy
hasard-apds9930 = { version = "0.1", default-features = false, features = ["arm"] }
```

## Usage

```rust
use embedded_hal_async::i2c::I2c;
use hasard_apds9930::{Apds9930, Error};

async fn run<I: I2c>(i2c: I) -> Result<(), Error<I::Error>> {
    let mut sensor = Apds9930::new_with_timer(i2c);
    sensor.init().await?;

    // Ambient light: Ch0 (visible + IR) and Ch1 (IR only)
    sensor.enable_light().await?;
    let light = sensor.light().await?;
    let _ = (light.clear, light.ir);

    // Proximity: 0 = far, larger values = closer
    sensor.enable_proximity().await?;
    let _near = sensor.proximity().await?;
    Ok(())
}
```

With your own delay: `Apds9930::new(i2c, my_delay)`.

### Ambient light

`light()` returns `LightData { clear, ir }`, the raw 16-bit counts of the two
photodiodes, and `Error::NotReady` until a new measurement is available. The
counts depend on the ALS gain and integration time; convert them to lux in the
application if needed, since the coefficients also depend on the glass in
front of the sensor.

```rust
use hasard_apds9930::{AlsGain, IntegrationTime, Settings};

sensor
    .set_settings(Settings::DEFAULT.with_als_gain(AlsGain::X16))
    .await?;
sensor
    .set_integration_time(IntegrationTime::from_cycles(64).unwrap()) // ~175 ms
    .await?;
```

### Proximity

`proximity()` returns the 16-bit proximity count. The default proximity
integration time is one cycle (2.73 ms); increase it for a longer ADC
conversion if needed:

```rust
sensor
    .set_proximity_integration_time(IntegrationTime::from_cycles(8).unwrap())
    .await?;
```

### Interrupts

```rust
sensor.set_proximity_thresholds(20, 500).await?; // low < high
sensor.set_proximity_interrupt(true).await?;
// ... on INT:
sensor.clear_proximity_interrupt().await?;
```

`set_light_thresholds(low, high)`, `set_light_interrupt(true)`,
`clear_light_interrupt()` and `clear_interrupts()` work the same way.

`INT` is an open-drain output: read it with your HAL's GPIO (for example an
async `Wait`), with a pull-up if your board has none.

### Driver options

```rust
use hasard_apds9930::Config;

let sensor = sensor.with_config(
    Config::DEFAULT
        .with_verify_writes(false)   // skip register read-back
        .with_probe_on_init(false),  // accept any ID
);
```

## Error handling

| Variant                    | Meaning                                          |
|----------------------------|--------------------------------------------------|
| `Error::I2c(e)`            | Bus failure (NACK, arbitration, ...)             |
| `Error::DeviceNotFound`    | `ID` register is not an APDS-9930 identifier     |
| `Error::NotReady`          | No new measurement available yet                 |
| `Error::InvalidThresholds` | Low threshold not below the high one             |
| `Error::VerifyFailed`      | Register read-back differs from what was written |

`Error` implements `Display` and `core::error::Error`.

## Hardware

The APDS-9930 has a fixed I²C address, `0x39`, and reports the identifier
`0x39`; `init()` also accepts `0x12`, reported by some modules.

| APDS-9930 board | MCU                           |
|-----------------|-------------------------------|
| VCC             | 3.3 V                         |
| GND             | GND                           |
| SDA             | I²C SDA                       |
| SCL             | I²C SCL                       |
| INT             | GPIO input (optional)         |
| VL              | 3.3 V (powers the IR LED)     |

`VL` must be powered for proximity to work: tie it to 3.3 V if the board has
no solder jumper for it. Some APDS-9930 modules are 3.3 V only; do not power
them from 5 V unless the breakout has its own regulator.

Many cheap modules are mislabeled: a board sold as APDS-9960 may contain an
APDS-9930 (`ID = 0x39`) and will not work with an APDS-9960 driver, while a
genuine APDS-9960 reports `0xAB`, `0x9C` or `0xA8`. Read the `ID` register
when a sensor misbehaves.

## Architecture

| Module        | Role                                                          |
|---------------|---------------------------------------------------------------|
| `register`    | Register map, bit masks and known device identifiers          |
| `config`      | Driver timing and safety options (`Config`)                   |
| `settings`    | `CONTROL` register, gains, LED drive, `IntegrationTime`       |
| `status`      | Decoded `STATUS` register                                     |
| `light`       | `LightData`: clear and infrared channels                      |
| `error`       | `Error<E>`                                                    |
| `driver`      | `Apds9930`: init, light, proximity, thresholds, interrupts    |
| `delay`       | `TimerDelay` for the selected backend                         |

## API overview

| Item                                   | Description                                      |
|----------------------------------------|--------------------------------------------------|
| `Apds9930::new_with_timer`             | Driver using the selected time backend           |
| `Apds9930::new`                        | Driver with your own `DelayNs`                   |
| `Apds9930::init`                       | Probe, apply defaults, power on                  |
| `Apds9930::enable_light` / `disable_light` | ALS / ambient light engine                   |
| `Apds9930::enable_proximity` / `disable_proximity` | Proximity engine                     |
| `Apds9930::light`                      | Read the clear and infrared channels             |
| `Apds9930::proximity`                  | Read the 16-bit proximity                        |
| `Apds9930::settings` / `set_settings`  | LED drive, proximity diode / gain, ALS gain      |
| `Apds9930::set_integration_time`       | ALS integration time                             |
| `Apds9930::set_proximity_integration_time` | Proximity integration time                   |
| `Apds9930::set_light_thresholds`       | ALS interrupt thresholds                         |
| `Apds9930::set_proximity_thresholds`   | Proximity interrupt thresholds                   |
| `Apds9930::set_light_interrupt` / `set_proximity_interrupt` | `INT` enables               |
| `Apds9930::clear_light_interrupt` / `clear_proximity_interrupt` / `clear_interrupts` | Clear `INT` |
| `Apds9930::shutdown` / `wake`          | Lowest power / power back on                     |
| `Apds9930::status`                     | Decoded `STATUS` register                        |
| `Apds9930::release`                    | Give back the I²C bus and the delay              |

## Minimum Supported Rust Version

Rust 1.85 or newer (edition 2024, like the other Hasard crates).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
