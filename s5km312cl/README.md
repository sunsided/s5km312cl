# ICLegend Micro S5KM312CL Radar Driver

> A platform-agnostic `embedded-hal` 1.0 driver for the configuration interface of the
> S5KM312CL 24 GHz FMCW radar SoC, plus a parser for its data SPI packets.

> **Status: reverse-engineered, not verified by the author on hardware.** ICLegend does not
> publish the register map. The driver follows the community map of
> [earlynerd/HLK-LD2450_FW](https://github.com/earlynerd/HLK-LD2450_FW), with an evidence tag
> on each register (see [`s5km312cl-registers`](https://crates.io/crates/s5km312cl-registers)).

On modules such as the HLK-LD2413 (ICLegend Xen108, with a Puya PY32F403), the HLK-LD2450 and
the Ai-Thinker Rd-03D, a microcontroller owns the chip and the host only sees a UART protocol.
This driver is for custom firmware on that microcontroller, or for boards that wire the chip
to the host directly.

- `no_std`, no `unsafe`, no allocation. I²C (`0x20` to `0x23`) or configuration SPI.
- Blocking API, plus an equivalent async API on `embedded-hal-async` behind the `async` feature
- Stop and start sequences, the stock HLK-LD2450 configuration (`init_stock`)
- `Waveform` in physical units (Hz, µs, chirps, samples), checked and encoded into registers
- **Band check:** `apply_waveform` rejects every sweep that leaves 24.000 to 24.250 GHz after
  quantization. Only `write_register_unchecked` bypasses it.
- `set_rx_gain` and `set_tx_power` with the vendor presets only (four gains, seven power
  levels from -2 to 12 dBm; the stock values are the defaults)
- `data::Packet::parse` for raw, range FFT, Doppler FFT and Doppler FFT peak packets of the
  data SPI (header, length, tail and checksum checks), with samples as
  `num_complex::Complex<i16>` and peaks as `data::PeakPair`
- `Waveform::range_per_bin_m` for the range axis. The `range_profile` example runs a range
  FFT with [`radar-dsp`](https://crates.io/crates/radar-dsp) on a parsed packet.

```rust,ignore
use s5km312cl::{data::Packet, RunConfig, S5km312cl, Waveform};

let mut radar = S5km312cl::new(i2c); // or S5km312cl::new_spi(spi)
radar.init_stock()?;
radar.apply_waveform(&Waveform { bandwidth_hz: 150_000_000, ..Waveform::STOCK })?;
radar.start(&RunConfig::STOCK)?;

// Capture a packet from the data SPI with your HAL's SPI slave and DMA, then:
let packet = Packet::parse(&captured)?;
for iq in packet.samples() { /* Complex<i16> */ }
```

> **Regulatory note.** The chip can sweep 23 to 27 GHz. Most countries allow only
> 24.000 to 24.250 GHz for such devices. Check the rules that apply where you transmit. The
> band check does not limit the transmit power; above the stock 5 dBm, check the radiated
> power against your limits.

## License

Licensed under the European Union Public Licence 1.2
([LICENSE-EUPL](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-EUPL)), the MIT
license ([LICENSE-MIT](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-MIT)) or the
Apache License 2.0 ([LICENSE-APACHE](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-APACHE)),
at your option.
