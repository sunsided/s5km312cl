//! # S5KM312CL behavioral model
//!
//! A model of the S5KM312CL configuration interface for host tests: a file of 128 16-bit
//! registers behind an I²C and an SPI target on [`fake_bus`].
//!
//! The model records every register write in order, tracks the hold state of the sweep
//! generator (`0x40` bit 14), and counts the writes to waveform and timing registers
//! (`0x42` to `0x5A`) while the generator runs. The real chip ignores such writes until the
//! next restart `[bench]`, so a correct driver never makes them.
//!
//! It does not model the data SPI, the RF front end or any timing.
//!
//! ```
//! use core::cell::RefCell;
//! use fake_bus::embedded_hal::i2c::I2c;
//! use s5km312cl_sim::{FakeI2c, S5km312clModel};
//!
//! let model = RefCell::new(S5km312clModel::new());
//! let mut bus = FakeI2c::new(&model);
//! bus.write(0x20, &[0x44, 0x00, 0x40]).unwrap();
//! assert_eq!(model.borrow().register(0x44), 0x0040);
//! ```

mod bus;

pub use bus::{FakeI2c, FakeSpi};

use s5km312cl_registers::{DEFAULT_DEVICE_ADDRESS, REGISTER_COUNT, SPI_READ};

/// The first register that latches only when the sweep generator restarts `[bench]`.
const FIRST_LATCHED: u8 = 0x42;

/// The last register that latches only when the sweep generator restarts `[bench]`.
const LAST_LATCHED: u8 = 0x5A;

/// The run control register (`0x40`).
const RUN_CONTROL: u8 = 0x40;

/// The hold bit of the run control register.
const HOLD_BIT: u16 = 0x4000;

/// The value of register `0x00` on an HLK-LD2450 `[bench]`.
pub const MODEL_CHIP_ID: u16 = 0x1207;

/// The phase of an I²C or SPI transfer.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Phase {
    /// Waits for the register address.
    Address,
    /// Received the high data byte of a write.
    WriteHigh,
    /// Waits for the low data byte of a write; holds the high byte.
    WriteLow(u8),
    /// Sends the high data byte of a read next.
    ReadHigh,
    /// Sends the low data byte of a read next.
    ReadLow,
    /// The transfer is complete; more bytes are not acknowledged.
    Done,
}

/// A behavioral model of the S5KM312CL configuration interface.
#[derive(Debug, Clone)]
pub struct S5km312clModel {
    /// The 7-bit I²C address.
    address: u8,
    /// The register file.
    registers: [u16; REGISTER_COUNT],
    /// Every write in order: `(address, value)`.
    writes: Vec<(u8, u16)>,
    /// The number of writes to `0x42..=0x5A` while the sweep generator ran.
    unlatched_writes: usize,
    /// The register that the current transfer addresses.
    pointer: u8,
    /// The phase of the current transfer.
    phase: Phase,
}

impl Default for S5km312clModel {
    fn default() -> Self {
        Self::new()
    }
}

impl S5km312clModel {
    /// Creates a model at the default I²C address `0x20`, with every register `0` except
    /// `0x00` ([`MODEL_CHIP_ID`]) and the sweep generator on hold.
    #[must_use]
    pub fn new() -> Self {
        Self::with_address(DEFAULT_DEVICE_ADDRESS)
    }

    /// Creates a model at the specified 7-bit I²C address.
    #[must_use]
    pub fn with_address(address: u8) -> Self {
        let mut model = Self {
            address,
            registers: [0; REGISTER_COUNT],
            writes: Vec::new(),
            unlatched_writes: 0,
            pointer: 0,
            phase: Phase::Done,
        };

        model.set_register(0x00, MODEL_CHIP_ID);
        model.set_register(RUN_CONTROL, 0x4207);
        model
    }

    /// Returns the 7-bit I²C address.
    #[must_use]
    pub fn address(&self) -> u8 {
        self.address
    }

    /// Returns the value of a register. Addresses above `0x7F` wrap.
    #[must_use]
    pub fn register(&self, address: u8) -> u16 {
        self.registers
            .get(usize::from(address & 0x7F))
            .copied()
            .unwrap_or_default()
    }

    /// Sets a register without recording a write, for example to simulate a readback value.
    pub fn set_register(&mut self, address: u8, value: u16) {
        if let Some(register) = self.registers.get_mut(usize::from(address & 0x7F)) {
            *register = value;
        }
    }

    /// Returns every write in order: `(address, value)`.
    #[must_use]
    pub fn writes(&self) -> &[(u8, u16)] {
        &self.writes
    }

    /// Clears the write log.
    pub fn clear_writes(&mut self) {
        self.writes.clear();
    }

    /// Returns the number of writes to the waveform and timing registers (`0x42` to `0x5A`)
    /// while the sweep generator ran. The real chip ignores them until the next restart.
    #[must_use]
    pub fn unlatched_writes(&self) -> usize {
        self.unlatched_writes
    }

    /// Returns `true` while the sweep generator is on hold.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.register(RUN_CONTROL) & HOLD_BIT != 0
    }

    /// Stores a complete register write.
    fn store(&mut self, value: u16) {
        let address = self.pointer & 0x7F;
        if (FIRST_LATCHED..=LAST_LATCHED).contains(&address) && !self.is_held() {
            self.unlatched_writes = self.unlatched_writes.saturating_add(1);
        }

        self.set_register(address, value);
        self.writes.push((address, value));
    }

    /// Starts an I²C transfer. Returns the acknowledge.
    pub fn i2c_start(&mut self, is_read: bool) -> bool {
        self.phase = if is_read {
            Phase::ReadHigh
        } else {
            Phase::Address
        };
        true
    }

    /// Receives one I²C byte. Returns the acknowledge.
    pub fn i2c_write(&mut self, byte: u8) -> bool {
        match self.phase {
            Phase::Address => {
                self.pointer = byte;
                self.phase = Phase::WriteHigh;
            }
            Phase::WriteHigh => self.phase = Phase::WriteLow(byte),
            Phase::WriteLow(high) => {
                self.store(u16::from_be_bytes([high, byte]));
                self.phase = Phase::Done;
            }
            Phase::ReadHigh | Phase::ReadLow | Phase::Done => return false,
        }

        true
    }

    /// Sends one I²C byte of the addressed register, high byte first.
    pub fn i2c_read(&mut self) -> u8 {
        let [high, low] = self.register(self.pointer).to_be_bytes();
        match self.phase {
            Phase::ReadHigh => {
                self.phase = Phase::ReadLow;
                high
            }
            Phase::ReadLow => {
                self.phase = Phase::Done;
                low
            }
            _ => 0xFF,
        }
    }

    /// Starts an SPI transfer (chip select asserted).
    pub fn spi_select(&mut self) {
        self.phase = Phase::Address;
    }

    /// Exchanges one SPI byte.
    ///
    /// The first byte holds the read bit and the address. A write then takes two data bytes;
    /// a read sends two data bytes.
    pub fn spi_transfer(&mut self, mosi: u8) -> u8 {
        match self.phase {
            Phase::Address => {
                self.pointer = mosi & !SPI_READ;
                self.phase = if mosi & SPI_READ == 0 {
                    Phase::WriteHigh
                } else {
                    Phase::ReadHigh
                };
                0
            }
            Phase::ReadHigh | Phase::ReadLow => self.i2c_read(),
            Phase::WriteHigh | Phase::WriteLow(_) => {
                self.i2c_write(mosi);
                0
            }
            Phase::Done => 0,
        }
    }
}
