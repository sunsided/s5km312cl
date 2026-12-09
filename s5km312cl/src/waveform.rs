//! The chirp waveform and its band check.
//!
//! A [`Waveform`] describes one chirp and one frame in physical units. [`Waveform::encode`]
//! checks it and turns it into register writes. The check guarantees that the swept band
//! stays inside [`BAND_MIN_HZ`] to [`BAND_MAX_HZ`] after quantization to the register
//! resolution.
//!
//! ```mermaid
//! flowchart LR
//!     W[Waveform] --> Q[quantize: start word, rise step, fall step]
//!     Q --> B{band check}
//!     B -- outside --> E[WaveformError::OutOfBand]
//!     B -- inside --> T{timing and sampling rules}
//!     T -- break --> F[WaveformError]
//!     T -- hold --> R[WaveformWrites]
//! ```
//!
//! > **Regulatory note.** The chip can sweep 23 to 27 GHz. Most countries allow only
//! > 24.000 to 24.250 GHz (ISM band) for such devices. Check the rules that apply where you
//! > transmit. The band check does not limit the transmit power.
//! >
//! > The check is only as good as the frequency formula: one LSB is `2400 MHz / 2^24`, decoded
//! > from the vendor GUI and community bench tests, not from ICLegend documentation. Measure
//! > the swept band with a spectrum analyzer before you rely on it. EU short-range-device
//! > rules for this kind of radar may be narrower than the ISM band (24.05 to 24.25 GHz).

use s5km312cl_registers::{
    RF_LSB_DENOMINATOR, RF_LSB_NUMERATOR_HZ, RF_LSB_SHIFT, RawSize, RegisterAddress, SampleCount,
    SampleStep, Sampling, hz_to_rf_word, rf_word_to_hz, split_words, time_words, us_to_counts,
};

/// The lowest frequency that a waveform may reach: 24.000 GHz.
pub const BAND_MIN_HZ: u64 = 24_000_000_000;

/// The highest frequency that a waveform may reach: 24.250 GHz.
pub const BAND_MAX_HZ: u64 = 24_250_000_000;

/// The shortest chirp start-up time T0, in microseconds `[vendor-gui]`.
pub const MIN_T0_US: u32 = 10;

/// The shortest up-ramp time T1, in microseconds `[vendor-gui]`.
pub const MIN_RAMP_UP_US: u32 = 128;

/// The shortest chirp stop time T3, in microseconds `[vendor-gui]`.
pub const MIN_STOP_US: u32 = 60;

/// The largest number of chirps per frame: 10 bits `[vendor-gui]`.
pub const MAX_CHIRPS: u16 = 1023;

/// The largest raw sample offset: 10 bits `[vendor-gui]`.
pub const MAX_SAMPLE_OFFSET: u16 = 1023;

/// The number of register writes that [`Waveform::encode`] produces.
pub const WAVEFORM_WRITES: usize = 28;

/// The register writes of a checked waveform, in order: `(address, value)`.
pub type WaveformWrites = [(u8, u16); WAVEFORM_WRITES];

/// A reason why a [`Waveform`] was rejected.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum WaveformError {
    /// The swept band leaves [`BAND_MIN_HZ`] to [`BAND_MAX_HZ`], or the frequency values
    /// overflow.
    OutOfBand,
    /// The bandwidth is too small for one frequency step per 5 ns tick, or the down-ramp
    /// is too long to return with at least one step.
    Bandwidth,
    /// A time is below its minimum, the down-ramp is shorter than a quarter of the up-ramp,
    /// or a time overflows the 28-bit counter.
    Timing,
    /// The number of chirps per frame is 0 or above [`MAX_CHIRPS`].
    Chirps,
    /// The sample window does not fit the up-ramp, or the offset exceeds
    /// [`MAX_SAMPLE_OFFSET`] `[vendor-gui]`.
    SampleWindow,
}

/// A chirp and frame description in physical units.
///
/// Times are in microseconds. A chirp is T0 (start-up), T1 (up-ramp), T2 (down-ramp) and
/// T3 (stop). A frame is a pre-delay, `chirps_per_frame` chirps and an idle time.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Waveform {
    /// The start frequency of the up-ramp, in hertz.
    pub start_hz: u64,
    /// The maximum swept bandwidth, in hertz. The encoded step rounds down, so the real
    /// span is at most this value.
    pub bandwidth_hz: u64,
    /// The chirp start-up time T0. At least [`MIN_T0_US`].
    pub t0_us: u32,
    /// The up-ramp time T1. At least [`MIN_RAMP_UP_US`].
    pub ramp_up_us: u32,
    /// The down-ramp time T2. At least a quarter of the up-ramp time.
    pub ramp_down_us: u32,
    /// The chirp stop time T3. At least [`MIN_STOP_US`].
    pub stop_us: u32,
    /// The number of chirps per frame, 1 to [`MAX_CHIRPS`].
    pub chirps_per_frame: u16,
    /// The delay before the first chirp of a frame.
    pub frame_pre_us: u32,
    /// The idle time after the last chirp of a frame.
    pub frame_idle_us: u32,
    /// The down-sampling step of the raw data.
    pub sample_step: SampleStep,
    /// The number of raw samples per chirp.
    pub sample_count: SampleCount,
    /// The start of the sample window in 2.5 MHz ADC clocks after the chirp start.
    pub sample_offset: u16,
}

impl Waveform {
    /// The stock waveform of the HLK-LD2450 `[stock]`: 24.025 GHz plus about 204 MHz,
    /// 1.2 ms chirps, 64 chirps per 89 ms frame, 512 samples at step 2.
    pub const STOCK: Self = Self {
        start_hz: 24_025_000_000,
        bandwidth_hz: 204_300_000,
        t0_us: 20,
        ramp_up_us: 420,
        ramp_down_us: 420,
        stop_us: 340,
        chirps_per_frame: 64,
        frame_pre_us: 2_200,
        frame_idle_us: 10_000,
        sample_step: SampleStep::Two,
        sample_count: SampleCount::S512,
        sample_offset: 60,
    };

    /// Returns the range covered by one bin of a range FFT of `fft_len` points over the raw
    /// samples of one chirp, in meters `[inferred]`.
    ///
    /// The raw sample rate is 2.5 MHz divided by the sample step `[vendor-gui]`, and the
    /// chirp slope is `bandwidth_hz / ramp_up_us`. One bin then covers
    /// `c · rate · T1 / (2 · bandwidth · fft_len)`. With an FFT as long as the sample
    /// window this is close to `c / (2 · swept bandwidth)`; the stock waveform gives about
    /// 0.75 m. The encoded step rounds down, so the real bins are up to one step wider.
    /// Returns `f64::INFINITY` for a bandwidth or FFT length of 0.
    #[must_use]
    pub fn range_per_bin_m(&self, fft_len: usize) -> f64 {
        /// The speed of light, in meters per second.
        const C_M_PER_S: f64 = 299_792_458.0;
        /// The ADC clock in samples per microsecond.
        const ADC_SAMPLES_PER_US: f64 = 2.5;

        #[expect(
            clippy::as_conversions,
            clippy::cast_precision_loss,
            reason = "bandwidths and FFT lengths far below 2^52 convert exactly"
        )]
        let denominator = 2.0_f64
            * f64::from(self.sample_step.factor())
            * self.bandwidth_hz as f64
            * fft_len as f64;

        C_M_PER_S * ADC_SAMPLES_PER_US * f64::from(self.ramp_up_us) / denominator
    }

    /// Checks the waveform and encodes it into register writes.
    ///
    /// # Errors
    ///
    /// Returns the first rule that the waveform breaks: [`WaveformError::OutOfBand`],
    /// [`WaveformError::Bandwidth`], [`WaveformError::Timing`], [`WaveformError::Chirps`]
    /// or [`WaveformError::SampleWindow`].
    pub fn encode(&self) -> Result<WaveformWrites, WaveformError> {
        let times = self.check_times()?;
        let frequency = self.frequency(times.ramp_up)?;
        self.check_chirps()?;
        self.check_sample_window()?;

        Ok(self.writes(&times, &frequency))
    }

    /// Converts the times into counts and checks the vendor minimums.
    fn check_times(&self) -> Result<Times, WaveformError> {
        let rules_hold = self.t0_us >= MIN_T0_US
            && self.ramp_up_us >= MIN_RAMP_UP_US
            && self.ramp_down_us >= self.ramp_up_us / 4
            && self.stop_us >= MIN_STOP_US;
        if !rules_hold {
            return Err(WaveformError::Timing);
        }

        let counts = |us: u32| us_to_counts(us).ok_or(WaveformError::Timing);
        let chirp_us = self
            .t0_us
            .checked_add(self.ramp_up_us)
            .and_then(|us| us.checked_add(self.ramp_down_us))
            .and_then(|us| us.checked_add(self.stop_us))
            .ok_or(WaveformError::Timing)?;

        Ok(Times {
            chirp: counts(chirp_us)?,
            t0: counts(self.t0_us)?,
            ramp_up: counts(self.ramp_up_us)?,
            ramp_down: counts(self.ramp_down_us)?,
            stop: counts(self.stop_us)?,
            frame_pre: counts(self.frame_pre_us)?,
            frame_idle: counts(self.frame_idle_us)?,
        })
    }

    /// Quantizes the frequencies and runs the band check.
    fn frequency(&self, ramp_up: u32) -> Result<Frequency, WaveformError> {
        let start_word = hz_to_rf_word(self.start_hz).ok_or(WaveformError::OutOfBand)?;
        let rise_step = rise_step(self.bandwidth_hz, ramp_up).ok_or(WaveformError::Bandwidth)?;
        let ramp_down = us_to_counts(self.ramp_down_us).ok_or(WaveformError::Timing)?;
        let fall_step = fall_step(rise_step, ramp_up, ramp_down).ok_or(WaveformError::Bandwidth)?;
        band(start_word, rise_step, ramp_up).ok_or(WaveformError::OutOfBand)?;

        Ok(Frequency {
            start_word,
            rise_step,
            fall_step,
        })
    }

    /// Checks the number of chirps per frame.
    fn check_chirps(&self) -> Result<(), WaveformError> {
        if (1..=MAX_CHIRPS).contains(&self.chirps_per_frame) {
            Ok(())
        } else {
            Err(WaveformError::Chirps)
        }
    }

    /// Checks that the sample window starts after T0 and ends before the end of the up-ramp.
    ///
    /// The vendor rules are `T1 · 2.5 MHz > step · size` and `T0 · 2.5 MHz < offset`
    /// `[vendor-gui]`. The window end rule follows from the window start `[inferred]`. The
    /// comparisons use half ADC clocks (5 per µs) to stay in integers.
    fn check_sample_window(&self) -> Result<(), WaveformError> {
        let half_clocks = |us: u32| u64::from(us).saturating_mul(5);
        let window = u64::from(self.sample_step.factor())
            .saturating_mul(u64::from(self.sample_count.samples()))
            .saturating_mul(2);
        let offset = u64::from(self.sample_offset).saturating_mul(2);
        let ramp_end = half_clocks(self.t0_us.saturating_add(self.ramp_up_us));

        let rules_hold = self.sample_offset <= MAX_SAMPLE_OFFSET
            && half_clocks(self.ramp_up_us) > window
            && half_clocks(self.t0_us) < offset
            && offset.saturating_add(window) <= ramp_end;
        if rules_hold {
            Ok(())
        } else {
            Err(WaveformError::SampleWindow)
        }
    }

    /// Builds the register writes of a checked waveform.
    fn writes(&self, times: &Times, frequency: &Frequency) -> WaveformWrites {
        use RegisterAddress as A;

        let [chirp_h, chirp_l] = time_pair(0, times.chirp);
        let [t0_h, t0_l] = time_pair(0, times.t0);
        let [t1_h, t1_l] = time_pair(1, times.ramp_up);
        let [t2_h, t2_l] = time_pair(2, times.ramp_down);
        let [t3_h, t3_l] = time_pair(0, times.stop);
        let [pre_h, pre_l] = time_pair(0, times.frame_pre);
        let [nop_h, nop_l] = time_pair(0, times.frame_idle);
        let [start_h, start_l] = split_words(frequency.start_word);
        let [rise_h, rise_l] = split_words(to_bits(frequency.rise_step));
        let [fall_h, fall_l] = split_words(to_bits(frequency.fall_step));

        let sampling = Sampling::new()
            .with_offset(self.sample_offset)
            .with_step(self.sample_step);
        // The low byte selects raw output; peak output needs 0x1B [vendor-gui].
        let size = RawSize::new()
            .with_mode(0x0C)
            .with_size_code(self.sample_count.code());

        [
            (A::CHIRP_TIME_H.addr(), chirp_h),
            (A::CHIRP_TIME_L.addr(), chirp_l),
            (A::CHIRPS_PER_FRAME.addr(), self.chirps_per_frame),
            (A::T0_H.addr(), t0_h),
            (A::T0_L.addr(), t0_l),
            (A::T1_H.addr(), t1_h),
            (A::T1_L.addr(), t1_l),
            (A::T2_H.addr(), t2_h),
            (A::T2_L.addr(), t2_l),
            (A::T3_H.addr(), t3_h),
            (A::T3_L.addr(), t3_l),
            (A::TICK_H.addr(), 0x0000),
            (A::TICK_L.addr(), 0x0001),
            (A::FRAME_PRE_H.addr(), pre_h),
            (A::FRAME_PRE_L.addr(), pre_l),
            (A::FRAME_NOP_H.addr(), nop_h),
            (A::FRAME_NOP_L.addr(), nop_l),
            (A::START_FREQ_H.addr(), start_h),
            (A::START_FREQ_L.addr(), start_l),
            (A::RISE_STEP_H.addr(), rise_h),
            (A::RISE_STEP_L.addr(), rise_l),
            (A::FALL_STEP_H.addr(), fall_h),
            (A::FALL_STEP_L.addr(), fall_l),
            (A::EXTRA_STEP_H.addr(), 0x0000),
            (A::EXTRA_STEP_L.addr(), 0x0000),
            (A::RAW_SAMPLING.addr(), sampling.into_bits()),
            (A::SAMPLE_OFFSET.addr(), 0xC000 | sampling.offset()),
            (A::RAW_PEAK_NUM.addr(), size.into_bits()),
        ]
    }
}

/// The times of a waveform in timer counts. Each fits in 28 bits.
#[derive(Debug, Copy, Clone)]
struct Times {
    /// The total chirp time T0 + T1 + T2 + T3.
    chirp: u32,
    /// The chirp start-up time T0.
    t0: u32,
    /// The up-ramp time T1.
    ramp_up: u32,
    /// The down-ramp time T2.
    ramp_down: u32,
    /// The chirp stop time T3.
    stop: u32,
    /// The frame pre-delay.
    frame_pre: u32,
    /// The frame idle time.
    frame_idle: u32,
}

/// The quantized frequency words of a waveform that passed the band check.
#[derive(Debug, Copy, Clone)]
struct Frequency {
    /// The start frequency word (`0x53:0x54`).
    start_word: u32,
    /// The up-ramp step per tick, positive.
    rise_step: i32,
    /// The down-ramp step per tick, negative.
    fall_step: i32,
}

/// Returns the two's complement bits of a signed step.
fn to_bits(step: i32) -> u32 {
    u32::from_be_bytes(step.to_be_bytes())
}

/// Encodes a time register pair whose count is already checked against 28 bits.
fn time_pair(flag: u8, counts: u32) -> [u16; 2] {
    time_words(flag, counts).unwrap_or_default()
}

/// Returns the largest up-ramp step per tick whose span does not exceed `bandwidth_hz`.
///
/// `span = step · ticks · 2400 MHz / 2^24`. Returns `None` if the step is 0 or the
/// arithmetic overflows.
#[must_use]
pub fn rise_step(bandwidth_hz: u64, ramp_ticks: u32) -> Option<i32> {
    let lsbs = bandwidth_hz
        .checked_mul(RF_LSB_DENOMINATOR)?
        .checked_div(RF_LSB_NUMERATOR_HZ)?;
    let step = lsbs.checked_div(u64::from(ramp_ticks))?;
    let step = i32::try_from(step).ok()?;
    (step > 0).then_some(step)
}

/// Returns the down-ramp step per tick that returns at most to the start frequency.
///
/// The magnitude rounds down, so `|fall| · down_ticks <= rise · up_ticks`. The down-ramp
/// therefore never sweeps below the start frequency. Returns `None` if the magnitude is 0
/// or the arithmetic overflows.
#[must_use]
pub fn fall_step(rise_step: i32, up_ticks: u32, down_ticks: u32) -> Option<i32> {
    let rise = u64::try_from(rise_step).ok()?;
    let magnitude = rise
        .checked_mul(u64::from(up_ticks))?
        .checked_div(u64::from(down_ticks))?;
    let magnitude = i32::try_from(magnitude).ok()?;
    (magnitude > 0).then(|| magnitude.saturating_neg())
}

/// Returns the swept band `(low, high)` in hertz if it lies inside [`BAND_MIN_HZ`] to
/// [`BAND_MAX_HZ`].
///
/// The low end is the start frequency. The high end adds `rise_step · ramp_ticks` LSBs of
/// `2400 MHz / 2^24`, rounded up. Returns `None` for a step that is not positive, on
/// overflow, or outside the band.
#[must_use]
pub fn band(start_word: u32, rise_step: i32, ramp_ticks: u32) -> Option<(u64, u64)> {
    let step = u64::try_from(rise_step).ok().filter(|step| *step > 0)?;
    let low = rf_word_to_hz(start_word);
    let span_lsbs = step.checked_mul(u64::from(ramp_ticks))?;
    let span_hz = span_lsbs
        .checked_mul(RF_LSB_NUMERATOR_HZ)?
        .checked_add(RF_LSB_DENOMINATOR - 1)?
        >> RF_LSB_SHIFT;
    let high = low.checked_add(span_hz)?;

    (low >= BAND_MIN_HZ && high <= BAND_MAX_HZ).then_some((low, high))
}
