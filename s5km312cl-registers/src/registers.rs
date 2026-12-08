//! Register addresses and typed registers.
//!
//! The names follow the vendor SDK where it names a register (`banyan.h` of the ICL1122
//! evaluation firmware, which uses the same register layout). The other names describe the
//! function from the community map.

use bitfield_struct::bitfield;

/// Register addresses.
///
/// Only the registers with a known function are listed. The other addresses exist but have
/// no known effect `[bench]`.
#[expect(
    non_camel_case_types,
    reason = "variants carry the register names of the vendor SDK"
)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum RegisterAddress {
    /// Possibly a chip ID or revision word; reads `0x1207` on an HLK-LD2450 `[bench]` `[inferred]`.
    CHIP_ID = 0x00,
    /// See [`OutputType`].
    DIG_FUN_SWITCH = 0x01,
    /// See [`Sampling`].
    RAW_SAMPLING = 0x02,
    /// See [`RawSize`].
    RAW_PEAK_NUM = 0x04,
    /// On-chip range FFT output size, 1 to 256 `[vendor-gui]`.
    FFT_NUM = 0x05,
    /// Data SPI output clock and lane merge `[vendor-gui]`. Almost every bit change stops the
    /// data stream `[bench]`. The vendor SDK name is `COB2CH`.
    SPI_OUTPUT = 0x06,
    /// Range FFT size in bits 11:10 (64, 128, 256); bit 15 is set while stopped `[vendor-gui]`.
    FFT_SIZE = 0x09,
    /// FFT output rate minus one in bits 15:14 `[vendor-gui]`.
    FFT_SETTING = 0x0A,
    /// `0xC000` plus a copy of the sample offset of [`Sampling`] `[vendor-gui]`.
    SAMPLE_OFFSET = 0x0B,
    /// On-chip Doppler FFT size, shifted left by 8 `[vendor-gui]`.
    DFFT_CHIRP_NUM = 0x0D,
    /// On-chip Doppler FFT rows, shifted left by 8 `[vendor-gui]`.
    DFFT_ROWS = 0x0E,
    /// Doppler peak detection gate bytes `[vendor-gui]`.
    PEAK_GATE = 0x14,
    /// Doppler peak detection velocity bytes `[vendor-gui]`.
    PEAK_VELOCITY = 0x15,
    /// Doppler peak detection setting `[vendor-gui]`.
    PEAK_SETTING = 0x17,
    /// The first of 16 Doppler peak thresholds (`0x20` to `0x2F`), each `mantissa[10:0] |
    /// exponent << 11` `[vendor-gui]`.
    PEAK_THRESHOLD_0 = 0x20,
    /// Data header format in bit 10 `[vendor-sdk]`.
    DIG_HEAD_INFO = 0x31,
    /// Doppler region of interest, bit 13 `[vendor-sdk]`.
    DFFT_ROI = 0x32,
    /// See [`RunControl`].
    RUN_CONTROL = 0x40,
    /// See [`PowerControl`].
    POWER_CONTROL = 0x41,
    /// Total chirp time, high word: phase flags `<< 12 | counts[27:16]` `[vendor-gui]`.
    CHIRP_TIME_H = 0x42,
    /// Total chirp time, low word: `counts[15:0]` `[vendor-gui]`.
    CHIRP_TIME_L = 0x43,
    /// See [`ChirpsPerFrame`].
    CHIRPS_PER_FRAME = 0x44,
    /// Chirp start-up time T0, high word `[vendor-gui]`.
    T0_H = 0x45,
    /// Chirp start-up time T0, low word `[vendor-gui]`.
    T0_L = 0x46,
    /// Up-ramp time T1, high word, phase flag 1. Sets the swept span with the rise step
    /// `[vendor-gui]`. No writable type: it changes the transmitted frequency span.
    T1_H = 0x47,
    /// Up-ramp time T1, low word `[vendor-gui]`. No writable type.
    T1_L = 0x48,
    /// Down-ramp time T2, high word, phase flag 2 `[vendor-gui]`. No writable type.
    T2_H = 0x49,
    /// Down-ramp time T2, low word `[vendor-gui]`. No writable type.
    T2_L = 0x4A,
    /// Chirp stop time T3, high word `[vendor-gui]`.
    T3_H = 0x4B,
    /// Chirp stop time T3, low word `[vendor-gui]`.
    T3_L = 0x4C,
    /// One timer tick, high word; constant `0x0000` in sawtooth mode `[vendor-gui]`.
    TICK_H = 0x4D,
    /// One timer tick, low word; constant `0x0001` in sawtooth mode `[vendor-gui]`.
    TICK_L = 0x4E,
    /// Frame pre-delay, high word `[vendor-gui]`.
    FRAME_PRE_H = 0x4F,
    /// Frame pre-delay, low word `[vendor-gui]`.
    FRAME_PRE_L = 0x50,
    /// Frame idle (NOP) time, high word `[vendor-gui]`.
    FRAME_NOP_H = 0x51,
    /// Frame idle (NOP) time, low word `[vendor-gui]`.
    FRAME_NOP_L = 0x52,
    /// Start frequency, high word: integer part of `f_VCO / 800 MHz` and fraction bits 23:16
    /// `[vendor-gui]`. No writable type. See [`rf_word_to_hz`](crate::rf_word_to_hz).
    START_FREQ_H = 0x53,
    /// Start frequency, low word: fraction bits 15:0 `[vendor-gui]`. No writable type.
    START_FREQ_L = 0x54,
    /// Up-ramp frequency step per 5 ns tick, high word (signed 32 bit) `[vendor-gui]`.
    /// No writable type.
    RISE_STEP_H = 0x55,
    /// Up-ramp frequency step, low word `[vendor-gui]`. No writable type.
    RISE_STEP_L = 0x56,
    /// Down-ramp frequency step per 5 ns tick, high word (signed 32 bit) `[vendor-gui]`.
    /// No writable type.
    FALL_STEP_H = 0x57,
    /// Down-ramp frequency step, low word `[vendor-gui]`. No writable type.
    FALL_STEP_L = 0x58,
    /// An additional step word, high half; the vendor writes `0` `[vendor-gui]` `[inferred]`.
    /// No writable type.
    EXTRA_STEP_H = 0x59,
    /// An additional step word, low half; the vendor writes `0` `[vendor-gui]` `[inferred]`.
    /// No writable type.
    EXTRA_STEP_L = 0x5A,
    /// Frame-to-power-down time in units of 0.64 µs `[vendor-gui]`.
    POWER_DOWN_TIME_H = 0x5B,
    /// Frame-to-power-down time in units of 0.64 µs `[vendor-gui]`.
    POWER_DOWN_TIME_L = 0x5C,
    /// Vendor constant `0x1919` `[vendor-gui]`.
    CONST_5D = 0x5D,
    /// Vendor constant `0xFF00`, cascade related `[vendor-gui]`.
    CASCADE = 0x5E,
    /// RX baseband common-mode trim 1 (`IVCM`), set with the RX gain code `[vendor-gui]`.
    RX_TRIM_1 = 0x61,
    /// RX baseband common-mode trim 2 `[vendor-gui]`.
    RX_TRIM_2 = 0x62,
    /// RX baseband common-mode trim 3 `[vendor-gui]`.
    RX_TRIM_3 = 0x63,
    /// RX baseband common-mode trim 4 `[vendor-gui]`.
    RX_TRIM_4 = 0x64,
    /// Baseband gain per channel, one nibble each, +2.6 dB per step `[bench]`.
    BB_GAIN = 0x65,
    /// See [`RxPaths`].
    LPF_CHANNEL_ENABLE = 0x66,
    /// See [`AdcEnable`].
    ADC_ENABLE = 0x67,
    /// TX constant `0x9990` `[vendor-gui]` `[stock]`.
    TX_CONST = 0x6C,
    /// TX power, paired with [`TX_POWER_B`](Self::TX_POWER_B) `[vendor-gui]`. No writable type.
    TX_POWER_A = 0x6D,
    /// See [`Lna`].
    LNA_CHANNEL_ENABLE = 0x6E,
    /// TX power, paired with [`TX_POWER_A`](Self::TX_POWER_A) `[vendor-gui]`. No writable type.
    TX_POWER_B = 0x70,
    /// See [`TxState`].
    TX_STATE = 0x72,
    /// Vendor constant `0x0021`. A change of ±1 silences both receivers `[bench]`.
    RX_CONST = 0x76,
}

impl RegisterAddress {
    /// Returns the 8-bit register address.
    #[must_use]
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum converts to its discriminant without loss"
    )]
    pub const fn addr(self) -> u8 {
        self as u8
    }
}

impl From<RegisterAddress> for u8 {
    fn from(address: RegisterAddress) -> Self {
        address.addr()
    }
}

/// [`DIG_FUN_SWITCH`](RegisterAddress::DIG_FUN_SWITCH) (`0x01`): data output type
/// `[vendor-gui]` `[vendor-sdk]` `[stock]`.
///
/// The bit meanings come from the vendor SDK. The other bits are set as in the vendor
/// values; use the constants.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct OutputType {
    /// Unknown. Setting it stops the raw stream `[bench]`.
    #[bits(1)]
    pub bit0: bool,
    /// Down-sampled raw ADC data (`DS RAW`).
    #[bits(1)]
    pub ds_raw: bool,
    /// Range FFT data.
    #[bits(1)]
    pub range_fft: bool,
    /// Unknown.
    #[bits(1)]
    pub bit3: bool,
    /// Doppler FFT peak list.
    #[bits(1)]
    pub peak_list: bool,
    /// Bits 11:5, set as in the vendor values.
    #[bits(7)]
    pub vendor_bits: u8,
    /// Doppler FFT data.
    #[bits(1)]
    pub doppler_fft: bool,
    /// Bits 15:13, set as in the vendor values.
    #[bits(3)]
    pub vendor_high: u8,
}

impl OutputType {
    /// No data output; the value while stopped `[vendor-gui]`.
    pub const OFF: Self = Self::from_bits(0x0000);
    /// Down-sampled raw ADC data `[vendor-gui]` `[stock]`.
    pub const RAW: Self = Self::from_bits(0x8222);
    /// Range (1D) FFT data `[vendor-gui]`.
    pub const RANGE_FFT: Self = Self::from_bits(0x8E24);
}

register!(OutputType, RegisterAddress::DIG_FUN_SWITCH, writable);

/// [`RAW_SAMPLING`](RegisterAddress::RAW_SAMPLING) (`0x02`): raw sample step and window
/// offset `[vendor-gui]` `[bench]`.
///
/// The offset applies at once. The step applies only after the sweep restarts
/// ([`RunControl`]). The step drops samples; it does not filter `[bench]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Sampling {
    /// The start of the sample window, in 2.5 MHz ADC clocks after the chirp start.
    #[bits(10)]
    pub offset: u16,
    /// Unused.
    #[bits(2)]
    __: u8,
    /// The down-sampling step.
    #[bits(2, default = SampleStep::One)]
    pub step: SampleStep,
    /// Unused.
    #[bits(2)]
    __: u8,
}

register!(Sampling, RegisterAddress::RAW_SAMPLING, writable);

/// The down-sampling step of the raw data: the chip keeps every n-th ADC sample.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum SampleStep {
    /// Every sample (2.5 MS/s).
    One = 0,
    /// Every 2nd sample (1.25 MS/s).
    Two = 1,
    /// Every 4th sample (625 kS/s).
    Four = 2,
    /// Every 8th sample (312.5 kS/s).
    Eight = 3,
}

impl SampleStep {
    /// Converts the 2-bit field value.
    #[must_use]
    pub const fn from_bits(value: u8) -> Self {
        match value & 0b11 {
            0 => Self::One,
            1 => Self::Two,
            2 => Self::Four,
            _ => Self::Eight,
        }
    }

    /// Returns the 2-bit field value.
    #[must_use]
    pub const fn into_bits(self) -> u8 {
        match self {
            Self::One => 0,
            Self::Two => 1,
            Self::Four => 2,
            Self::Eight => 3,
        }
    }

    /// Returns the step as a factor: 1, 2, 4 or 8.
    #[must_use]
    pub const fn factor(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
            Self::Eight => 8,
        }
    }
}

/// [`RAW_PEAK_NUM`](RegisterAddress::RAW_PEAK_NUM) (`0x04`): raw record size `[vendor-gui]`
/// `[bench]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RawSize {
    /// The low byte: `0x0C`, or `0x1B` for the Doppler peak output `[vendor-gui]`.
    #[bits(8)]
    pub mode: u8,
    /// The sample count code: `0` to `4` for 64, 128, 256, 512 or 1024 samples per chirp.
    /// See [`SampleCount`].
    #[bits(3)]
    pub size_code: u8,
    /// Unused.
    #[bits(5)]
    __: u8,
}

register!(RawSize, RegisterAddress::RAW_PEAK_NUM, writable);

/// The number of raw samples per chirp.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[repr(u8)]
pub enum SampleCount {
    /// 64 samples.
    S64 = 0,
    /// 128 samples.
    S128 = 1,
    /// 256 samples.
    S256 = 2,
    /// 512 samples.
    S512 = 3,
    /// 1024 samples.
    S1024 = 4,
}

impl SampleCount {
    /// Returns the code for [`RawSize::size_code`].
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::S64 => 0,
            Self::S128 => 1,
            Self::S256 => 2,
            Self::S512 => 3,
            Self::S1024 => 4,
        }
    }

    /// Returns the number of samples.
    #[must_use]
    pub const fn samples(self) -> u32 {
        match self {
            Self::S64 => 64,
            Self::S128 => 128,
            Self::S256 => 256,
            Self::S512 => 512,
            Self::S1024 => 1024,
        }
    }
}

/// [`RUN_CONTROL`](RegisterAddress::RUN_CONTROL) (`0x40`): sweep generator run control
/// `[vendor-gui]` `[stock]` `[bench]`.
///
/// Waveform and timing registers take effect only when the hold bit is released.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RunControl {
    /// Bits 13:0, set as in the vendor values.
    #[bits(14)]
    pub vendor_bits: u16,
    /// Holds the sweep generator.
    #[bits(1)]
    pub hold: bool,
    /// Unused.
    #[bits(1)]
    __: bool,
}

impl RunControl {
    /// Holds the sweep generator for configuration or stop `[vendor-gui]`.
    pub const HOLD: Self = Self::from_bits(0x4207);
    /// Runs the sweep generator `[vendor-gui]`.
    pub const RUN: Self = Self::from_bits(0x0207);
}

register!(RunControl, RegisterAddress::RUN_CONTROL, writable);

/// [`POWER_CONTROL`](RegisterAddress::POWER_CONTROL) (`0x41`): power control
/// `[datasheet]` `[vendor-gui]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PowerControl {
    /// Bits 3:0, set as in the vendor values.
    #[bits(4)]
    pub vendor_low: u8,
    /// Keeps the RF transceiver and the baseband on during the frame idle time. When clear,
    /// they power down automatically in each idle time `[datasheet]` (Rev 1.3, page 9).
    #[bits(1)]
    pub keep_on: bool,
    /// Bits 15:5, set as in the vendor values.
    #[bits(11)]
    pub vendor_high: u16,
}

impl PowerControl {
    /// Automatic low power in the frame idle time `[vendor-gui]` `[stock]`.
    pub const AUTO_LOW_POWER: Self = Self::from_bits(0xC844);
    /// No automatic low power `[vendor-gui]`.
    pub const ALWAYS_ON: Self = Self::from_bits(0xC874);
    /// The value while stopped `[vendor-gui]`.
    pub const STOPPED: Self = Self::from_bits(0x0004);
}

register!(PowerControl, RegisterAddress::POWER_CONTROL, writable);

/// [`CHIRPS_PER_FRAME`](RegisterAddress::CHIRPS_PER_FRAME) (`0x44`): chirps per frame
/// `[vendor-gui]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ChirpsPerFrame {
    /// The number of chirps, 1 to 1023.
    #[bits(10)]
    pub chirps: u16,
    /// Unused.
    #[bits(6)]
    __: u8,
}

register!(ChirpsPerFrame, RegisterAddress::CHIRPS_PER_FRAME, writable);

/// [`LPF_CHANNEL_ENABLE`](RegisterAddress::LPF_CHANNEL_ENABLE) (`0x66`): receive path enables
/// `[vendor-gui]` `[bench]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RxPaths {
    /// The raw register value.
    #[bits(16)]
    pub value: u16,
}

impl RxPaths {
    /// Both receivers.
    pub const BOTH: Self = Self::from_bits(0x0F00);
    /// RX1 only.
    pub const RX1: Self = Self::from_bits(0x0A00);
    /// RX2 only.
    pub const RX2: Self = Self::from_bits(0x0500);
    /// Both receivers off.
    pub const OFF: Self = Self::from_bits(0x0000);
}

register!(RxPaths, RegisterAddress::LPF_CHANNEL_ENABLE, writable);

/// [`ADC_ENABLE`](RegisterAddress::ADC_ENABLE) (`0x67`): ADC enables `[vendor-gui]` `[stock]`
/// `[bench]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct AdcEnable {
    /// The raw register value.
    #[bits(16)]
    pub value: u16,
}

impl AdcEnable {
    /// Both ADCs.
    pub const BOTH: Self = Self::from_bits(0x1E40);
    /// The RX1 ADC only.
    pub const RX1: Self = Self::from_bits(0x1840);
    /// The RX2 ADC only.
    pub const RX2: Self = Self::from_bits(0x0640);
    /// Both ADCs off.
    pub const OFF: Self = Self::from_bits(0x0040);
    /// The value while stopped.
    pub const STOPPED: Self = Self::from_bits(0x0000);
}

register!(AdcEnable, RegisterAddress::ADC_ENABLE, writable);

/// [`LNA_CHANNEL_ENABLE`](RegisterAddress::LNA_CHANNEL_ENABLE) (`0x6E`): LNA enables and gain
/// `[vendor-gui]` `[stock]` `[bench]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Lna {
    /// Bits 13:0: gain settings, set as in the vendor values.
    #[bits(14)]
    pub gain_bits: u16,
    /// Enables the RX2 LNA.
    #[bits(1)]
    pub rx2: bool,
    /// Enables the RX1 LNA.
    #[bits(1)]
    pub rx1: bool,
}

impl Lna {
    /// RX gain code 0 or 1 (29.5 or 27.4 dB), both LNAs on `[vendor-gui]` `[stock]`.
    pub const STOCK: Self = Self::from_bits(0xC3FC);
}

register!(Lna, RegisterAddress::LNA_CHANNEL_ENABLE, writable);

/// [`TX_STATE`](RegisterAddress::TX_STATE) (`0x72`): transmitter state `[vendor-gui]`
/// `[stock]`.
#[bitfield(u16)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct TxState {
    /// The raw register value.
    #[bits(16)]
    pub value: u16,
}

impl TxState {
    /// Transmitter stopped.
    pub const STOPPED: Self = Self::from_bits(0x0650);
    /// Transmitter running on the legacy gain path, as on the HLK-LD2450.
    pub const RUNNING: Self = Self::from_bits(0x0653);
    /// Transmitter running on the newer vendor gain path.
    pub const RUNNING_NEW_GAIN: Self = Self::from_bits(0x0793);
}

register!(TxState, RegisterAddress::TX_STATE, writable);
