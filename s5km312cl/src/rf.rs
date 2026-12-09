//! Receive gain and transmit power: the vendor presets.
//!
//! Both settings span several registers whose bit fields are not documented. The presets
//! here are the vendor tool's values, as decoded by the community register map; nothing
//! else can be written through them. The chip applies these analog registers at once, also
//! while it runs `[bench]`.
//!
//! > **Regulatory note.** The transmit power values are nominal conducted power. The
//! > radiated power adds the antenna gain, which is not known for most modules. Check the
//! > limits that apply where you transmit (in the US, Part 15.249 allows about 12.7 dBm EIRP
//! > average in this band) before you go above the stock [`TxPower::Dbm5`].

use s5km312cl_registers::RegisterAddress;

/// A receive gain preset `[vendor-gui]` `[stock]` `[bench]`.
///
/// Each preset sets the baseband common-mode trims (`0x61` to `0x64`) and the LNA register
/// (`0x6E`) together. Every preset turns both LNAs on, also one that was
/// turned off through [`Lna`](s5km312cl_registers::Lna).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum RxGain {
    /// Code 0: 29.5 dB; the input saturates at -27.5 dBm.
    Db29_5,
    /// Code 1: 27.4 dB; the input saturates at -24.5 dBm. The HLK-LD2450 setting.
    #[default]
    Db27_4,
    /// Code 2: 24.0 dB; the input saturates at -22.0 dBm.
    Db24_0,
    /// Code 3: 19.8 dB; the input saturates at -17.0 dBm.
    Db19_8,
}

impl RxGain {
    /// Returns the register writes of the preset, in order: `(address, value)`.
    #[must_use]
    pub const fn writes(self) -> [(u8, u16); 5] {
        let (trim, lna) = match self {
            Self::Db29_5 => (0x02B5, 0xC3FC),
            Self::Db27_4 => (0x0021, 0xC3FC),
            Self::Db24_0 => (0x03EF, 0xC390),
            Self::Db19_8 => (0x10EF, 0xEBB4),
        };

        [
            (RegisterAddress::RX_TRIM_1.addr(), trim),
            (RegisterAddress::RX_TRIM_2.addr(), trim),
            (RegisterAddress::RX_TRIM_3.addr(), trim),
            (RegisterAddress::RX_TRIM_4.addr(), trim),
            (RegisterAddress::LNA_CHANNEL_ENABLE.addr(), lna),
        ]
    }
}

/// A transmit power preset, nominal conducted power `[vendor-gui]` `[stock]`.
///
/// The vendor table has 35 entries from -2 to 12 dBm; only the seven below are public. On
/// the bench, the steps from 1 to 12 dBm changed the received level by only about 4.5 dB,
/// and the near-range noise rose with them, so a higher power gained almost no SNR
/// `[bench]`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum TxPower {
    /// -2 dBm, the minimum.
    DbmMinus2,
    /// 1 dBm.
    Dbm1,
    /// 3 dBm.
    Dbm3,
    /// 5 dBm: the HLK-LD2450 setting.
    #[default]
    Dbm5,
    /// 7 dBm.
    Dbm7,
    /// 9 dBm.
    Dbm9,
    /// 12 dBm, the maximum. See the regulatory note in the [module docs](self).
    Dbm12,
}

impl TxPower {
    /// Returns the register writes of the preset, in order: `(address, value)`.
    #[must_use]
    pub const fn writes(self) -> [(u8, u16); 2] {
        let (a, b) = match self {
            Self::DbmMinus2 => (0x9740, 0x26A0),
            Self::Dbm1 => (0x9580, 0x22A0),
            Self::Dbm3 => (0x9980, 0x22A0),
            Self::Dbm5 => (0x9580, 0x26A0),
            Self::Dbm7 => (0x9B80, 0x26A0),
            Self::Dbm9 => (0x9580, 0x2EA0),
            Self::Dbm12 => (0x9DC0, 0x3EA0),
        };

        [
            (RegisterAddress::TX_POWER_A.addr(), a),
            (RegisterAddress::TX_POWER_B.addr(), b),
        ]
    }
}
