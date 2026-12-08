# ICLegend Micro S5KM312CL Registers

> A typed, reverse-engineered register map of the S5KM312CL 24 GHz FMCW radar SoC, on
> [`hardware-registers`](https://crates.io/crates/hardware-registers).

> **Reverse-engineered, not verified by the author on hardware.** ICLegend does not publish
> the register map. This crate follows the community map of
> [earlynerd/HLK-LD2450_FW](https://github.com/earlynerd/HLK-LD2450_FW) (MIT). Every item names
> its evidence: `[datasheet]`, `[vendor-gui]`, `[vendor-sdk]`, `[stock]`, `[bench]` or
> `[inferred]`.

- 16-bit registers with 8-bit addresses, big-endian on I²C (address `0x20` to `0x23`) and SPI
- Typed registers for output type, sampling, record size, run control, power control,
  chirps per frame, receive paths, ADC enables, LNA and transmitter state
- Encoders for the 32-bit time and frequency register pairs
- The stock HLK-LD2450 configuration table (`STOCK_CONFIG`)

The registers that set the transmitted frequency span (`0x47` to `0x4A`, `0x53` to `0x5A`)
and the transmit power (`0x6D`, `0x70`) have no writable types. The
[`s5km312cl`](https://crates.io/crates/s5km312cl) driver writes them only after a band check.

```rust
use s5km312cl_registers::{rf_word_to_hz, RunControl, time_words, us_to_counts};

assert!(RunControl::HOLD.hold());
assert_eq!(time_words(1, us_to_counts(420).unwrap()), Some([0x1001, 0x4820]));
assert_eq!(rf_word_to_hz(0x0A02_AAAB) / 1_000_000, 24_025);
```

## License

Licensed under the European Union Public Licence 1.2
([LICENSE-EUPL](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-EUPL)), the MIT
license ([LICENSE-MIT](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-MIT)) or the
Apache License 2.0 ([LICENSE-APACHE](https://github.com/sunsided/s5km312cl/blob/main/LICENSE-APACHE)),
at your option. The stock configuration table comes from an MIT-licensed project, see
`src/stock.rs`.
