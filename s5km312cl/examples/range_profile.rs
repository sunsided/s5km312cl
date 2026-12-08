//! Turns one raw data-SPI packet into a range profile with `radar-dsp`.
//!
//! The packet is synthesized: one chirp of the stock waveform with an ideal reflector at
//! 3 m, encoded as the chip would send it on `SPI_MOSI_0`. On hardware, the bytes come from
//! the SPI slave capture instead. The example parses the packet, applies a Hann window,
//! runs the range FFT and reports the strongest bin as a distance.
//!
//! ```mermaid
//! flowchart LR
//!     bytes[captured bytes] --> parse[Packet::parse]
//!     parse --> window[Hann window]
//!     window --> fft[radar_dsp::fft::Fft]
//!     fft --> peak[strongest bin x range_per_bin_m]
//! ```
//!
//! Run it with `cargo run --example range_profile`.

use core::f64::consts::PI;
use num_complex::Complex;
use radar_dsp::fft::Fft;
use s5km312cl::Waveform;
use s5km312cl::data::{DataError, Packet, PacketKind, checksum};

/// The distance of the synthetic reflector, in meters.
const TARGET_M: f64 = 3.0;

/// The amplitude of the synthetic beat tone, in ADC counts.
const AMPLITUDE: f64 = 8_000.0;

/// The header of a raw packet on `SPI_MOSI_0`, chirp 0, without the count: `0xAA`, lane
/// `0b00`, type `0b10` `[datasheet]`.
const RAW_HEADER: u32 = 0xAA20_0000;

/// The low half of the matching tail word: lane `0b00`, type `0b10`, chirp 0, `0x55`.
const RAW_TAIL: u16 = 0x2055;

fn main() {
    let waveform = Waveform::STOCK;
    let bytes = synthetic_packet(&waveform);

    let parsed: Result<Packet<'_>, DataError> = Packet::parse(&bytes);
    assert!(parsed.is_ok(), "the synthetic packet is valid: {parsed:?}");
    let Ok(packet) = parsed else { return };
    assert_eq!(packet.kind(), PacketKind::Raw, "a raw packet");

    let profile = range_profile(&packet);
    let bin_m = waveform.range_per_bin_m(profile.len());
    let (bin, power) = strongest_bin(&profile);
    let range_m = f64::from(bin) * bin_m;

    println!(
        "strongest bin {bin} of {}: {range_m:.2} m (power {power:.0}), {bin_m:.3} m per bin",
        profile.len(),
    );
    assert!(
        (range_m - TARGET_M).abs() <= bin_m,
        "the peak is within one bin of the reflector"
    );
}

/// Builds a raw packet of one chirp whose samples hold the beat tone of a reflector at
/// [`TARGET_M`]: the tone completes one cycle per FFT bin of range.
fn synthetic_packet(waveform: &Waveform) -> Vec<u8> {
    let samples = waveform.sample_count.samples();
    let fft_len = usize::try_from(samples).unwrap_or(usize::MAX);
    let cycles_per_sample = TARGET_M / waveform.range_per_bin_m(fft_len) / f64::from(samples);

    let data: Vec<u8> = (0..samples)
        .flat_map(|n| {
            let phase = 2.0_f64 * PI * cycles_per_sample * f64::from(n);
            let [i_high, i_low] = to_count(AMPLITUDE * phase.cos()).to_be_bytes();
            let [q_high, q_low] = to_count(AMPLITUDE * phase.sin()).to_be_bytes();
            [i_high, i_low, q_high, q_low]
        })
        .collect();

    let count = samples.saturating_add(1);
    let mut bytes = (RAW_HEADER | count).to_be_bytes().to_vec();
    bytes.extend_from_slice(&data);
    bytes.extend_from_slice(&checksum(&data).to_be_bytes());
    bytes.extend_from_slice(&RAW_TAIL.to_be_bytes());
    bytes
}

/// Rounds a sample value to an ADC count.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "the amplitude stays inside i16; `as` saturates"
)]
fn to_count(value: f64) -> i16 {
    value.round() as i16
}

/// Returns the power of each range bin: Hann window, complex FFT, squared magnitude.
fn range_profile(packet: &Packet<'_>) -> Vec<f32> {
    let len = packet.len();
    let weights = hann(len);
    let mut buffer: Vec<Complex<f32>> = packet
        .samples()
        .zip(weights)
        .map(|(sample, weight)| {
            Complex::new(f32::from(sample.re), f32::from(sample.im)).scale(weight)
        })
        .collect();

    Fft::new(len).process(&mut buffer);
    buffer.iter().map(Complex::norm_sqr).collect()
}

/// Returns the `len` weights of a periodic Hann window.
fn hann(len: usize) -> impl Iterator<Item = f32> {
    let len_f = f64::from(u32::try_from(len).unwrap_or(u32::MAX));
    (0..u32::try_from(len).unwrap_or(u32::MAX)).map(move |n| {
        let weight = 0.5_f64 - 0.5_f64 * (2.0_f64 * PI * f64::from(n) / len_f).cos();
        to_f32(weight)
    })
}

/// Narrows a window weight between 0 and 1 to `f32`.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a weight between 0 and 1 only loses precision"
)]
fn to_f32(value: f64) -> f32 {
    value as f32
}

/// Returns the index and power of the strongest bin; `(0, 0.0)` for an empty profile.
fn strongest_bin(profile: &[f32]) -> (u32, f32) {
    profile
        .iter()
        .zip(0_u32..)
        .max_by(|(a, _), (b, _)| a.total_cmp(b))
        .map_or((0, 0.0_f32), |(&power, bin)| (bin, power))
}
