# Changelog

## [0.1.0] - 2026-12-10

### Added
- Initial release.
- Async driver on `embedded-hal-async` 1.0 (`I2c` + `DelayNs`).
- Layered modules: `register`, `config`, `settings`, `status`, `light`,
  `error`, `driver`.
- Backend features aligned with the Hasard ecosystem: `riscv` / `time-riscv`
  (`hasard-time`) and `arm` / `time-arm` (`embassy-time`), mutually exclusive.
- `TimerDelay` and `Apds9930::new_with_timer` for the selected backend.
- Ambient light measurement (`LightData`, Ch0 clear / Ch1 infrared), 16-bit
  proximity reading and interrupt thresholds with ordering validation.
- Typed `CONTROL` settings: LED drive, proximity diode, proximity gain and
  ALS gain.
- Separate ALS (`ATIME`) and proximity (`PTIME`) integration times.
- ALS and proximity interrupts with individual and global clears.
- Shutdown / wake.
- Write verification (read-back), device probing at init and `NotReady`
  instead of stale measurements.
- `Error<E>` with `Display` and `core::error::Error`.
- Optional `defmt` feature.
