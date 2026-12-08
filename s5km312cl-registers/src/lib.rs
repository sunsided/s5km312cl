//! # ICLegend Micro S5KM312CL registers
//!
//! This crate provides a typed map of the configuration registers of the S5KM312CL 24 GHz
//! FMCW radar SoC.
//!
//! > **Reverse-engineered.** ICLegend does not publish the register map. The datasheet
//! > refers to a Technical Reference Manual that is not public. This map follows the
//! > community map of the `earlynerd/HLK-LD2450_FW` project (MIT), cross-checked against
//! > register names in vendor SDK code. Each item names its evidence:
//! >
//! > - `[datasheet]`: DS10006 Rev 1.3 or Rev 1.6.
//! > - `[vendor-gui]`: the decoded EVBKS5 evaluation-kit software.
//! > - `[vendor-sdk]`: vendor initialization tables and register names in SDK sources.
//! > - `[stock]`: the startup sequence of the HLK-LD2450 module.
//! > - `[bench]`: bench tests on an HLK-LD2450.
//! > - `[inferred]`: a guess from value patterns, not confirmed.
//!
//! The chip has 128 registers (`0x00` to `0x7F`) of 16 bits. Each register has an 8-bit
//! address. The data is big-endian (most significant byte first) on I²C and on SPI
//! `[datasheet]`.
//!
//! On SPI, the first byte holds the read bit ([`SPI_READ`]) and the 7-bit register address,
//! and two data bytes follow `[datasheet]`.
//!
//! The registers that set the transmitted frequency span (`0x47` to `0x4A` and `0x53` to
//! `0x5A`) have addresses in [`RegisterAddress`], but no writable types. Change them only
//! through the band check of the `s5km312cl` driver.

#![no_std]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

/// Exports commonly used traits.
pub mod prelude {
    pub use crate::{Register, WritableRegister};
    pub use hardware_registers::i2c::{DeviceAddress7, I2CRegister};
    pub use hardware_registers::register_address::RegisterAddress8;
    pub use hardware_registers::sizes::R2;
    pub use hardware_registers::spi::SPIRegister;
    pub use hardware_registers::{
        FromBits, HardwareRegister, ToBits, TryFromBits, WritableHardwareRegister,
    };
}

/// Implements the register traits for a 16-bit register type at an address.
///
/// `writable` adds the write traits. Every bit pattern decodes, so reading is infallible.
macro_rules! register {
    ($type:ident, $addr:expr) => {
        impl $crate::prelude::HardwareRegister<$crate::prelude::R2> for $type {}

        impl ::hardware_registers::Register<$crate::prelude::RegisterAddress8, $crate::prelude::R2>
            for $type
        {
            type Backing = u16;

            const REGISTER_ADDRESS: $crate::prelude::RegisterAddress8 =
                $crate::prelude::RegisterAddress8::new(($addr).addr());
        }

        impl
            $crate::prelude::I2CRegister<
                $crate::prelude::DeviceAddress7,
                $crate::prelude::RegisterAddress8,
                $crate::prelude::R2,
            > for $type
        {
            const DEFAULT_DEVICE_ADDRESS: $crate::prelude::DeviceAddress7 =
                $crate::prelude::DeviceAddress7::new($crate::DEFAULT_DEVICE_ADDRESS);
        }

        impl $crate::prelude::SPIRegister<$crate::prelude::RegisterAddress8, $crate::prelude::R2>
            for $type
        {
        }

        impl $crate::prelude::ToBits for $type {
            type Target = u16;

            #[inline]
            fn to_bits(&self) -> Self::Target {
                (*self).into()
            }
        }

        impl $crate::prelude::FromBits<u16> for $type {
            #[inline]
            fn from_bits(value: u16) -> Self {
                value.into()
            }

            #[inline]
            fn from_bits_ref(value: &u16) -> Self {
                (*value).into()
            }
        }

        impl $crate::Register for $type {
            const ADDRESS: $crate::RegisterAddress = $addr;
        }
    };
    ($type:ident, $addr:expr, writable) => {
        register!($type, $addr);
        impl $crate::prelude::WritableHardwareRegister<$crate::prelude::R2> for $type {}
        impl $crate::WritableRegister for $type {}
    };
}

mod registers;
mod stock;
mod words;

pub use registers::*;
pub use stock::STOCK_CONFIG;
pub use words::*;

/// The I²C address with pins 27 and 28 both low `[datasheet]` (Table 5-4).
///
/// Pins 27 and 28 select the addresses `0x20` to `0x23`.
pub const DEFAULT_DEVICE_ADDRESS: u8 = 0x20;

/// The highest I²C address that pins 27 and 28 can select `[datasheet]` (Table 5-4).
pub const MAX_DEVICE_ADDRESS: u8 = 0x23;

/// The read bit in the first byte of a configuration SPI transfer. Writes leave it cleared
/// `[datasheet]` (Figures 8-7 and 8-8).
pub const SPI_READ: u8 = 0x80;

/// The number of configuration registers: `0x00` to `0x7F` `[datasheet]` (7-bit SPI address).
pub const REGISTER_COUNT: usize = 128;

/// A 16-bit configuration register.
///
/// Every bit pattern decodes, so reading is infallible.
pub trait Register:
    prelude::I2CRegister<prelude::DeviceAddress7, prelude::RegisterAddress8, prelude::R2>
    + prelude::SPIRegister<prelude::RegisterAddress8, prelude::R2>
    + prelude::FromBits<u16>
    + prelude::ToBits<Target = u16>
    + From<u16>
    + Into<u16>
    + Copy
{
    /// The address of the register.
    const ADDRESS: RegisterAddress;
}

/// A register that the driver may write without a band check.
pub trait WritableRegister: Register + prelude::WritableHardwareRegister<prelude::R2> {}
