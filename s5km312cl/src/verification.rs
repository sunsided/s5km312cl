//! Kani proof harnesses. Built only under `cargo kani`.

use crate::{BAND_MAX_HZ, BAND_MIN_HZ, band, fall_step};

/// Proof: every band that [`band`] accepts lies inside [`BAND_MIN_HZ`] to [`BAND_MAX_HZ`], and
/// [`band`] never panics.
#[kani::proof]
fn band_stays_inside() {
    let start_word: u32 = kani::any();
    let rise_step: i32 = kani::any();
    let ramp_ticks: u32 = kani::any();

    if let Some((low, high)) = band(start_word, rise_step, ramp_ticks) {
        assert!(low >= BAND_MIN_HZ, "the low end is inside the band");
        assert!(high <= BAND_MAX_HZ, "the high end is inside the band");
        assert!(low <= high, "the band is not inverted");
    }
}

/// Proof: the down-ramp never sweeps further than the up-ramp, so it ends at or above the
/// start frequency.
#[kani::proof]
fn fall_returns_at_most_to_start() {
    let rise_step: i32 = kani::any();
    let up_ticks: u32 = kani::any();
    let down_ticks: u32 = kani::any();

    if let Some(fall) = fall_step(rise_step, up_ticks, down_ticks) {
        let up = i64::from(rise_step) * i64::from(up_ticks);
        let down = i64::from(fall) * i64::from(down_ticks);
        assert!(fall < 0, "the down-ramp step is negative");
        assert!(
            down + up >= 0,
            "the down-ramp does not pass the start frequency"
        );
    }
}
