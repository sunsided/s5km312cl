# Third-party sources

| File | Origin | License |
|---|---|---|
| `earlynerd-S5KM312CL_REGISTER_MAP.md` | `docs/S5KM312CL_REGISTER_MAP.md` of <https://github.com/earlynerd/HLK-LD2450_FW>, commit `92d0ed11cc34aed8361077462621bf7e6dedee64`, unchanged. Relative links in it point into that repository. | MIT, Copyright (c) 2026 earlynerd (`earlynerd-LICENSE.txt`) |

`s5km312cl-registers/src/stock.rs` holds the `ld2450_mode_2_ram_initial` table of
`output/radar_init/radar_init_data.h` from the same commit, under the same license.

Sources cited for cross-checks only, not copied:

- <https://github.com/HQU-gxy/EVB1122_USBHS_Datatransfer>, `Middleware/common/inc/banyan.h`:
  vendor SDK register names (`DIG_FUN_SWITCH`, `RAW_PEAK_NUM`, `FFT_NUM`, `FFT_SETTING`,
  `DFFT_CHIRP_NUM`, `DIG_HEAD_INFO`, `DFFT_ROI`, `LPF_CHANNEL_ENABLE`, `LNA_CHANNEL_ENABLE`).
  The ICL1122 on that board is said to share the S5KM312CL register layout; not confirmed.
- <https://github.com/Ai-Thinker-AIoT/Ai-Thinker-Radar>, `project/D103/src/ICLM_KS5_LowPower.c`:
  vendor low-power tables (`0x41 = 0xC864` and `0x4804`), consistent with the map.
- `firmware/src/radar_wire.c` of the earlynerd project: the data packet checksum (16-bit sum of
  all 16-bit halves) and the 11-bit count field, both checked on hardware there.
