//! # ICLegend Micro S5KM312CL radar driver
//!
//! A platform-agnostic `embedded-hal` 1.0 driver for the configuration interface of the
//! S5KM312CL 24 GHz FMCW radar SoC, plus a parser for the packets of its data SPI.
//!
//! > **Reverse-engineered, not verified by the author on hardware.** ICLegend does not
//! > publish the register map. The driver follows the community map that the
//! > [`s5km312cl-registers`](s5km312cl_registers) crate documents, with an evidence tag on
//! > each item.
//!
//! On modules such as the HLK-LD2413 (ICLegend Xen108), HLK-LD2450 and Ai-Thinker Rd-03D,
//! a microcontroller owns the chip. This driver runs on that microcontroller, in custom
//! firmware, or on a board that wires the chip to the host directly.
//!
//! ```mermaid
//! flowchart LR
//!     host[host MCU] -- I2C or SPI: S5km312cl --> chip[S5KM312CL]
//!     chip -- data SPI, chip is master --> cap[SPI slave + DMA]
//!     cap -- bytes --> parse[Packet::parse]
//! ```
//!
//! ```
//! # use core::cell::RefCell;
//! # use s5km312cl_sim::{FakeI2c, S5km312clModel};
//! use s5km312cl::{RunConfig, S5km312cl, Waveform};
//!
//! # let model = RefCell::new(S5km312clModel::new());
//! # let i2c = FakeI2c::new(&model);
//! let mut radar = S5km312cl::new(i2c);
//! radar.init_stock()?;
//! radar.apply_waveform(&Waveform::STOCK)?;
//! radar.start(&RunConfig::STOCK)?;
//! # assert!(!model.borrow().is_held());
//! # Ok::<(), s5km312cl::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! **Regulatory note.** [`S5km312cl::apply_waveform`] rejects every waveform whose sweep
//! leaves 24.000 to 24.250 GHz. [`S5km312cl::write_register_unchecked`] bypasses that check.

#![deny(missing_docs)]
#![no_std]
#![forbid(unsafe_code)]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

#[cfg(feature = "async")]
#[cfg_attr(docsrs, doc(cfg(feature = "async")))]
pub mod asynch;
pub mod data;
mod driver;
mod interface;
pub mod rf;
#[cfg(kani)]
mod verification;
mod waveform;

pub use driver::{Error, RunConfig, STOP_SEQUENCE};
#[cfg(feature = "async")]
pub use interface::AsyncInterface;
pub use interface::{I2cInterface, Interface, SpiInterface};
pub use rf::{RxGain, TxPower};
pub use s5km312cl_registers as registers;
pub use s5km312cl_registers::{
    DEFAULT_DEVICE_ADDRESS, OutputType, PowerControl, STOCK_CONFIG, SampleCount, SampleStep,
};
pub use waveform::{
    BAND_MAX_HZ, BAND_MIN_HZ, MAX_CHIRPS, MAX_SAMPLE_OFFSET, MIN_RAMP_UP_US, MIN_STOP_US,
    MIN_T0_US, WAVEFORM_WRITES, Waveform, WaveformError, WaveformWrites, band, fall_step,
    rise_step,
};

pub use blocking::S5km312cl;

/// The blocking driver.
mod blocking {
    crate::driver::define_driver!(crate::Interface, [], []);
}
