//! The driver body, shared by the blocking and the async driver.
//!
//! [`define_driver!`] expands once with plain functions on [`Interface`](crate::Interface)
//! and once with `async` functions on [`AsyncInterface`](crate::AsyncInterface), inserting
//! `.await` after every bus access. The register sequences are constants outside the macro.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Held: power-up
//!     Held --> Held: init_stock / apply_waveform
//!     Held --> Running: start
//!     Running --> Held: stop
//! ```

use crate::WaveformError;
use s5km312cl_registers::{
    AdcEnable, OutputType, PowerControl, RegisterAddress, RunControl, TxState,
};

/// The stop sequence `[vendor-gui]` `[stock]`: hold the sweep generator, power down, set the
/// FFT block to its stopped value, turn off the output, the ADCs and the transmitter.
pub const STOP_SEQUENCE: [(u8, u16); 6] = [
    (
        RegisterAddress::RUN_CONTROL.addr(),
        RunControl::HOLD.into_bits(),
    ),
    (
        RegisterAddress::POWER_CONTROL.addr(),
        PowerControl::STOPPED.into_bits(),
    ),
    (RegisterAddress::FFT_SIZE.addr(), 0xE901),
    (
        RegisterAddress::DIG_FUN_SWITCH.addr(),
        OutputType::OFF.into_bits(),
    ),
    (
        RegisterAddress::ADC_ENABLE.addr(),
        AdcEnable::STOPPED.into_bits(),
    ),
    (
        RegisterAddress::TX_STATE.addr(),
        TxState::STOPPED.into_bits(),
    ),
];

/// The settings that [`start`](crate::S5km312cl::start) writes.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RunConfig {
    /// The data output type.
    pub output: OutputType,
    /// The power mode during the frame idle time.
    pub power: PowerControl,
}

impl RunConfig {
    /// The stock run settings `[stock]`: raw data, automatic low power.
    pub const STOCK: Self = Self {
        output: OutputType::RAW,
        power: PowerControl::AUTO_LOW_POWER,
    };

    /// The start sequence `[vendor-gui]` `[stock]`: transmitter, ADCs, output type, power
    /// mode, then release the sweep generator.
    #[must_use]
    pub fn start_sequence(&self) -> [(u8, u16); 5] {
        [
            (
                RegisterAddress::TX_STATE.addr(),
                TxState::RUNNING.into_bits(),
            ),
            (
                RegisterAddress::ADC_ENABLE.addr(),
                AdcEnable::BOTH.into_bits(),
            ),
            (
                RegisterAddress::DIG_FUN_SWITCH.addr(),
                self.output.into_bits(),
            ),
            (
                RegisterAddress::POWER_CONTROL.addr(),
                self.power.into_bits(),
            ),
            (
                RegisterAddress::RUN_CONTROL.addr(),
                RunControl::RUN.into_bits(),
            ),
        ]
    }
}

impl Default for RunConfig {
    fn default() -> Self {
        Self::STOCK
    }
}

/// An error of an operation that checks its input before it writes.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    /// A bus error.
    Bus(E),
    /// The waveform was rejected; nothing was written.
    Waveform(WaveformError),
}

impl<E> From<E> for Error<E> {
    fn from(error: E) -> Self {
        Self::Bus(error)
    }
}

/// Defines the driver struct and its methods.
///
/// `$iface` is the interface trait, `$($async)?` is empty or `async`, and `$($await)*` is
/// empty or `.await`.
macro_rules! define_driver {
    ($iface:path, [$($async:tt)?], [$($await:tt)*]) => {
        use $crate::driver::{Error, RunConfig, STOP_SEQUENCE};
        use $crate::interface::{I2cInterface, SpiInterface};
        use $crate::{RxGain, TxPower, Waveform};
        use s5km312cl_registers::{Register, RunControl, WritableRegister, STOCK_CONFIG};

        /// S5KM312CL driver for the configuration interface.
        ///
        /// The chip starts with the sweep generator on hold. Configure it with
        /// [`init_stock`](Self::init_stock) and optionally
        /// [`apply_waveform`](Self::apply_waveform), then call [`start`](Self::start).
        #[derive(Debug)]
        pub struct S5km312cl<IFACE> {
            /// The configuration interface.
            iface: IFACE,
        }

        impl<I2C> S5km312cl<I2cInterface<I2C>> {
            /// Creates a driver for a device on I²C at address `0x20`. Performs no bus
            /// access.
            pub fn new(i2c: I2C) -> Self {
                Self::from_interface(I2cInterface::new(i2c))
            }

            /// Creates a driver for a device on I²C at the specified 7-bit address (`0x20`
            /// to `0x23`). Performs no bus access.
            pub fn with_address(i2c: I2C, address: u8) -> Self {
                Self::from_interface(I2cInterface::with_address(i2c, address))
            }

            /// Consumes the driver and returns the I²C bus.
            pub fn release(self) -> I2C {
                self.iface.release()
            }
        }

        impl<SPI> S5km312cl<SpiInterface<SPI>> {
            /// Creates a driver for a device on the configuration SPI. Performs no bus
            /// access.
            pub fn new_spi(spi: SPI) -> Self {
                Self::from_interface(SpiInterface::new(spi))
            }

            /// Consumes the driver and returns the SPI device.
            pub fn release(self) -> SPI {
                self.iface.release()
            }
        }

        impl<IFACE> S5km312cl<IFACE> {
            /// Creates a driver on the specified interface. Performs no bus access.
            pub fn from_interface(iface: IFACE) -> Self {
                Self { iface }
            }

            /// Consumes the driver and returns the interface.
            pub fn into_interface(self) -> IFACE {
                self.iface
            }
        }

        impl<IFACE> S5km312cl<IFACE>
        where
            IFACE: $iface,
        {
            /// Reads a typed register.
            ///
            /// # Errors
            ///
            /// Returns an error if the bus transfer fails.
            pub $($async)? fn read<R: Register>(&mut self) -> Result<R, IFACE::Error> {
                let value = self.iface.read(R::ADDRESS.addr()) $($await)* ?;
                Ok(R::from(value))
            }

            /// Writes a typed register. Registers that change the transmitted band have no
            /// writable type; see [`apply_waveform`](Self::apply_waveform).
            ///
            /// # Errors
            ///
            /// Returns an error if the bus transfer fails.
            pub $($async)? fn write<R: WritableRegister>(&mut self, value: R) -> Result<(), IFACE::Error> {
                self.iface.write(R::ADDRESS.addr(), value.into()) $($await)*
            }

            /// Reads any register by its 8-bit address.
            ///
            /// # Errors
            ///
            /// Returns an error if the bus transfer fails.
            pub $($async)? fn read_register(&mut self, address: u8) -> Result<u16, IFACE::Error> {
                self.iface.read(address) $($await)*
            }

            /// Writes any register by its 8-bit address, without a check.
            ///
            /// **Regulatory warning.** Writes to `0x47` to `0x4A` and `0x53` to `0x5A` set the
            /// transmitted frequency span, and `0x6D` and `0x70` the transmit power. A wrong
            /// value can transmit outside 24.000 to 24.250 GHz, which is not allowed in most
            /// countries. A change of `0x76` silences both receivers `[bench]`. Prefer
            /// [`apply_waveform`](Self::apply_waveform), which checks the band.
            ///
            /// # Errors
            ///
            /// Returns an error if the bus transfer fails.
            pub $($async)? fn write_register_unchecked(&mut self, address: u8, value: u16) -> Result<(), IFACE::Error> {
                self.iface.write(address, value) $($await)*
            }

            /// Writes register pairs in order.
            ///
            /// # Errors
            ///
            /// Returns an error if a bus transfer fails. The writes before it stay applied.
            $($async)? fn write_all(&mut self, writes: &[(u8, u16)]) -> Result<(), IFACE::Error> {
                for &(address, value) in writes {
                    self.iface.write(address, value) $($await)* ?;
                }

                Ok(())
            }

            /// Stops the chip: holds the sweep generator and turns off the transmitter, the
            /// ADCs and the data output ([`STOP_SEQUENCE`]).
            ///
            /// # Errors
            ///
            /// Returns an error if a bus transfer fails.
            pub $($async)? fn stop(&mut self) -> Result<(), IFACE::Error> {
                self.write_all(&STOP_SEQUENCE) $($await)*
            }

            /// Stops the chip and writes the stock HLK-LD2450 configuration
            /// ([`STOCK_CONFIG`]). The sweep generator stays on hold; call
            /// [`start`](Self::start) next.
            ///
            /// The stock waveform sweeps 24.025 to about 24.229 GHz.
            ///
            /// # Errors
            ///
            /// Returns an error if a bus transfer fails.
            pub $($async)? fn init_stock(&mut self) -> Result<(), IFACE::Error> {
                self.write_all(&STOCK_CONFIG) $($await)*
            }

            /// Checks a waveform, holds the sweep generator and writes the waveform. Call
            /// [`start`](Self::start) next: the chip applies the waveform only when the
            /// sweep generator restarts `[bench]`.
            ///
            /// It also sets the low byte of [`RAW_PEAK_NUM`](s5km312cl_registers::RegisterAddress::RAW_PEAK_NUM)
            /// (`0x04`) to `0x0C`, the raw output mode. Doppler peak output needs `0x1B`
            /// there `[vendor-gui]`; write it after this call.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Waveform`] without a bus access if the waveform breaks a
            /// rule, in particular if it leaves 24.000 to 24.250 GHz. Returns
            /// [`Error::Bus`] if a bus transfer fails.
            pub $($async)? fn apply_waveform(&mut self, waveform: &Waveform) -> Result<(), Error<IFACE::Error>> {
                let writes = waveform.encode().map_err(Error::Waveform)?;
                self.write(RunControl::HOLD) $($await)* ?;
                self.write_all(&writes) $($await)* ?;
                Ok(())
            }

            /// Starts the chip with the start sequence of [`RunConfig::start_sequence`]: the
            /// transmitter, both ADCs, the output type and the power mode, then the sweep
            /// generator.
            ///
            /// # Errors
            ///
            /// Returns an error if a bus transfer fails.
            pub $($async)? fn start(&mut self, config: &RunConfig) -> Result<(), IFACE::Error> {
                self.write_all(&config.start_sequence()) $($await)*
            }

            /// Writes a receive gain preset. Applies at once, also while running `[bench]`.
            /// Turns both LNAs on.
            ///
            /// # Errors
            ///
            /// Returns an error if a bus transfer fails. The writes before it stay applied.
            pub $($async)? fn set_rx_gain(&mut self, gain: RxGain) -> Result<(), IFACE::Error> {
                self.write_all(&gain.writes()) $($await)*
            }

            /// Writes a transmit power preset. Applies at once, also while running
            /// `[bench]`. See the regulatory note of [`TxPower`].
            ///
            /// # Errors
            ///
            /// Returns an error if a bus transfer fails. The writes before it stay applied.
            pub $($async)? fn set_tx_power(&mut self, power: TxPower) -> Result<(), IFACE::Error> {
                self.write_all(&power.writes()) $($await)*
            }
        }
    };
}

pub(crate) use define_driver;
