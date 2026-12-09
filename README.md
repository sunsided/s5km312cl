# ICLegend Micro S5KM312CL 24 GHz FMCW Radar

A `no_std` Rust driver workspace for the ICLegend Micro S5KM312CL 24 GHz FMCW radar SoC
(1 TX, 2 RX, 16-bit ADCs, on-chip range and Doppler FFT).

> **Status: written blind.** No S5KM312CL is wired to a host yet. The driver is tested against
> a behavioral model of the configuration interface and against packets built from the
> datasheet tables. ICLegend does not publish the register map; everything register-level
> comes from a community reverse-engineering effort (see [Sources](#sources)).

| Crate | Purpose |
|---|---|
| [`s5km312cl-registers`](https://github.com/sunsided/s5km312cl/tree/main/s5km312cl-registers) | Typed register map on `hardware-registers`, with an evidence tag per register, the time and frequency encoders, and the stock HLK-LD2450 configuration |
| [`s5km312cl`](https://github.com/sunsided/s5km312cl/tree/main/s5km312cl) | Driver: I²C or configuration SPI, blocking and async, stop/start sequences, `Waveform` with a 24.000 to 24.250 GHz band check, data SPI packet parser |
| `s5km312cl-sim` | Behavioral model of the configuration interface on `fake-bus` (tests only, never published) |

## Where the chip is reachable

On every known module a microcontroller owns the chip, and the module's connector only
carries a UART protocol of that microcontroller's firmware:

| Module | Microcontroller | Notes |
|---|---|---|
| Hi-Link HLK-LD2413 (ICLegend Xen108 / XenD/P108Y) | Puya PY32F403 (Cortex-M4) | 1 RX used. SWD on J2. The UART protocol has its own crate, `ld2413`. |
| Hi-Link HLK-LD2450 | JieLi BR23 (per that project) | Custom firmware exists: [earlynerd/HLK-LD2450_FW](https://github.com/earlynerd/HLK-LD2450_FW) |
| Ai-Thinker Rd-03D (V1) | — | The V2 uses another chip. |

This driver is for custom firmware on such a microcontroller, or for a board that wires the
chip to the host directly. Pins 23 and 24 select the configuration interface (UART, I²C or
SPI) at reset; pin 25 selects raw ADC output or the data SPI/UART.

## Evidence tags

Each register and value in the docs carries one or more tags:

| Tag | Meaning |
|---|---|
| `[datasheet]` | DS10006 Rev 1.3 or Rev 1.6 |
| `[vendor-gui]` | The decoded EVBKS5 evaluation-kit software (via the community map) |
| `[vendor-sdk]` | Register names and tables in vendor SDK sources |
| `[stock]` | The startup sequence of the HLK-LD2450 module |
| `[bench]` | Bench tests on an HLK-LD2450 (community) |
| `[inferred]` | A guess from value patterns, not confirmed |

## Regulatory note

The chip can sweep 23 to 27 GHz with up to 12 dBm output. Most countries allow only
24.000 to 24.250 GHz for such devices. `apply_waveform` rejects every sweep outside that band
after quantization (proptest and a Kani proof cover the check). `write_register_unchecked`
bypasses it. The band check does not limit the transmit power: `set_tx_power` takes only the
vendor presets (up to 12 dBm conducted), but the radiated power adds the unknown antenna gain.

## Sources

- [docs/datasheets](https://github.com/sunsided/s5km312cl/tree/main/docs/datasheets): download links and SHA-256 hashes for DS10006 Rev 1.3
  and 1.6, the AN10001 hardware design guide and the brochure. The PDFs are not in the
  repository: ICLegend keeps all rights.
- [docs/third-party](https://github.com/sunsided/s5km312cl/tree/main/docs/third-party): the community register map (MIT) and the sources cited
  for cross-checks.

## Gaps

- The Technical Reference Manual and AN10047 (I²C configuration guide) are not public.
- Most bit meanings are reverse-engineered. The ICL1122 SDK names fit, but the ICL1122 is not
  confirmed to share the register layout.
- Not implemented: the configuration UART, the per-channel baseband gain (`0x65`, bench only)
  and the 28 transmit power presets that are not public.
- No configuration API for Doppler FFT and peak output (`0x04` low byte, `0x0D`, `0x0E`,
  `0x14` to `0x2F`); use unchecked register writes. `apply_waveform` resets `0x04` to raw output.
- The Doppler peak packet length field is ambiguous in the datasheet; the parser reads it as
  data words plus 1 `[inferred]`.

## License

Licensed under the European Union Public Licence 1.2 ([LICENSE-EUPL](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-EUPL)), the MIT
license ([LICENSE-MIT](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-MIT)) or the Apache License 2.0 ([LICENSE-APACHE](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-APACHE)),
at your option. Third-party files carry their own terms, see [REUSE.toml](https://github.com/sunsided/s5km312cl/blob/main/REUSE.toml).
