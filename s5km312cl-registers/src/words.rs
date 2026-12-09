//! Encodings of the values that span two registers: times and frequencies.
//!
//! A 32-bit value occupies a register pair. The lower address holds the high word
//! `[vendor-gui]`.

/// Timer counts per microsecond: one count is 5 ns `[vendor-gui]` `[bench]`.
pub const COUNTS_PER_US: u32 = 200;

/// The largest count that a time register pair holds: 28 bits `[vendor-gui]`.
pub const MAX_COUNTS: u32 = 0x0FFF_FFFF;

/// The numerator of one frequency LSB at RF, in hertz: `2400 MHz / 2^24` `[vendor-gui]`.
///
/// One LSB is about 143.05 Hz. The synthesizer runs at a third of the RF frequency.
pub const RF_LSB_NUMERATOR_HZ: u64 = 2_400_000_000;

/// The denominator of one frequency LSB at RF as a power of two: `2^24` `[vendor-gui]`.
///
/// Code divides by shifting, which keeps the Kani band proof fast.
pub const RF_LSB_SHIFT: u32 = 24;

/// The denominator of one frequency LSB at RF: `2^24` `[vendor-gui]`.
pub const RF_LSB_DENOMINATOR: u64 = 1 << RF_LSB_SHIFT;

/// Splits a 32-bit value into the high word and the low word of a register pair.
#[must_use]
pub const fn split_words(value: u32) -> [u16; 2] {
    let [a, b, c, d] = value.to_be_bytes();
    [u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d])]
}

/// Joins the high word and the low word of a register pair into a 32-bit value.
#[must_use]
pub const fn join_words(high: u16, low: u16) -> u32 {
    let [a, b] = high.to_be_bytes();
    let [c, d] = low.to_be_bytes();
    u32::from_be_bytes([a, b, c, d])
}

/// Encodes a time register pair: the phase flag in bits 15:12 of the high word, and the
/// count in the remaining 28 bits `[vendor-gui]`.
///
/// The phase flag is 1 for the up-ramp T1, 2 for the down-ramp T2, and 0 otherwise.
/// Returns `None` if the flag does not fit in 4 bits or the count exceeds [`MAX_COUNTS`].
#[must_use]
pub const fn time_words(flag: u8, counts: u32) -> Option<[u16; 2]> {
    if flag > 0xF || counts > MAX_COUNTS {
        return None;
    }

    let [high, low] = split_words(counts);
    Some([high | (u16::from_be_bytes([0, flag]) << 12), low])
}

/// Converts a microsecond time into timer counts. Returns `None` on overflow of
/// [`MAX_COUNTS`].
#[must_use]
pub const fn us_to_counts(us: u32) -> Option<u32> {
    match us.checked_mul(COUNTS_PER_US) {
        Some(counts) if counts <= MAX_COUNTS => Some(counts),
        _ => None,
    }
}

/// Converts a start frequency word (`0x53:0x54`) into the RF frequency in hertz, rounded
/// down `[vendor-gui]`.
///
/// The stock word `0x0A02_AAAB` gives about 24.025 GHz.
#[must_use]
pub fn rf_word_to_hz(word: u32) -> u64 {
    // u32::MAX * 2.4e9 < u64::MAX: the product cannot overflow.
    u64::from(word).wrapping_mul(RF_LSB_NUMERATOR_HZ) >> RF_LSB_SHIFT
}

/// Converts an RF frequency in hertz into the nearest start frequency word.
///
/// Returns `None` if the word does not fit in 32 bits.
#[must_use]
pub fn hz_to_rf_word(hz: u64) -> Option<u32> {
    let rounded = hz
        .checked_mul(RF_LSB_DENOMINATOR)?
        .checked_add(RF_LSB_NUMERATOR_HZ >> 1)?;
    u32::try_from(rounded.checked_div(RF_LSB_NUMERATOR_HZ)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test: the stock start frequency is 24.025 GHz.
    #[test]
    fn stock_start_frequency() {
        let hz = rf_word_to_hz(0x0A02_AAAB);
        assert!(hz.abs_diff(24_025_000_000) < 200, "{hz}");
        assert_eq!(hz_to_rf_word(24_025_000_000), Some(0x0A02_AAAB));
    }

    /// Test: the stock up-ramp time pair encodes 420 µs with phase flag 1.
    #[test]
    fn stock_up_ramp_words() {
        let counts = us_to_counts(420).unwrap();
        assert_eq!(time_words(1, counts), Some([0x1001, 0x4820]));
        assert_eq!(
            time_words(0, us_to_counts(1200).unwrap()),
            Some([0x0003, 0xA980])
        );
        assert_eq!(time_words(16, 0), None);
        assert_eq!(time_words(0, MAX_COUNTS + 1), None);
    }

    /// Test: split and join are inverse.
    #[test]
    fn split_join() {
        assert_eq!(split_words(0x0A02_AAAB), [0x0A02, 0xAAAB]);
        assert_eq!(join_words(0xFFFF, 0xFFEF), 0xFFFF_FFEF);
    }
}
