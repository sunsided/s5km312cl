# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0](https://github.com/sunsided/s5km312cl/releases/tag/v0.1.0) - 2026-12-09

### Added

- First version.
- `set_rx_gain` and `set_tx_power` with the `RxGain` and `TxPower` presets.
- Doppler FFT peak packets: `PacketKind::DopplerPeaks` and `Packet::peaks`.
- `Waveform::range_per_bin_m` and the `range_profile` example on `radar-dsp`.

### Changed

- The minimum supported Rust version is 1.88.
