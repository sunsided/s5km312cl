//! Property tests: the band check and the packet parser.

use proptest::prelude::*;
use s5km312cl::data::Packet;
use s5km312cl::registers::{SampleCount, SampleStep, join_words, rf_word_to_hz};
use s5km312cl::{BAND_MAX_HZ, BAND_MIN_HZ, Waveform};

/// Returns the value written to a register.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a missing register write must fail the test"
)]
fn written(writes: &[(u8, u16)], address: u8) -> u16 {
    writes
        .iter()
        .find(|(written, _)| *written == address)
        .map(|&(_, value)| value)
        .unwrap()
}

/// A waveform with random frequency, bandwidth and ramp times around the band.
fn waveforms() -> impl Strategy<Value = Waveform> {
    (
        23_900_000_000_u64..24_300_000_000,
        0_u64..400_000_000,
        128_u32..2_000,
        32_u32..2_000,
    )
        .prop_map(
            |(start_hz, bandwidth_hz, ramp_up_us, ramp_down_us)| Waveform {
                start_hz,
                bandwidth_hz,
                ramp_up_us,
                ramp_down_us,
                sample_step: SampleStep::One,
                sample_count: SampleCount::S64,
                ..Waveform::STOCK
            },
        )
}

/// The swept band of encoded writes, rebuilt from the register values.
struct Sweep {
    /// The start frequency in hertz.
    start_hz: u64,
    /// The up-ramp span in hertz.
    span_hz: u64,
    /// The down-ramp span minus the up-ramp span in LSBs; never positive when correct.
    overshoot: i64,
}

/// Rebuilds the sweep from the register writes of a waveform.
#[expect(
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    reason = "a test helper on values that the encoder bounded to the band"
)]
fn sweep(writes: &[(u8, u16)]) -> Sweep {
    let pair = |high: u8| join_words(written(writes, high), written(writes, high + 1));
    let signed = |high: u8| i64::from(i32::from_be_bytes(pair(high).to_be_bytes()));
    let ticks = |high: u8| i64::from(pair(high) & 0x0FFF_FFFF);

    let up = signed(0x55) * ticks(0x47);
    let down = signed(0x57) * ticks(0x49);
    Sweep {
        start_hz: rf_word_to_hz(pair(0x53)),
        span_hz: u64::try_from(up).unwrap() * 2_400_000_000_u64 / (1_u64 << 24_u32),
        overshoot: -(up + down),
    }
}

proptest! {
    /// Test: every encoded waveform sweeps inside the band, rebuilt from its register values.
    #[test]
    fn encoded_waveforms_stay_in_band(waveform in waveforms()) {
        if let Ok(writes) = waveform.encode() {
            let sweep = sweep(&writes);
            prop_assert!(sweep.start_hz >= BAND_MIN_HZ);
            prop_assert!(sweep.start_hz.saturating_add(sweep.span_hz) <= BAND_MAX_HZ);
            prop_assert!(sweep.overshoot <= 0, "the down-ramp passes the start");
            prop_assert!(sweep.span_hz <= waveform.bandwidth_hz.saturating_add(200));
        }
    }

    /// Test: the parser never panics on arbitrary bytes.
    #[test]
    fn parser_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        prop_assert!(Packet::parse(&bytes).is_err() || bytes.len() >= 12);
    }
}
