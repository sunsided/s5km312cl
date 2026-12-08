//! Configuration bus interfaces: I²C and SPI.
//!
//! The chip has a third configuration interface, a UART with odd parity `[datasheet]`. The
//! driver does not support it.

use s5km312cl_registers::{DEFAULT_DEVICE_ADDRESS, SPI_READ};

/// Register access over a configuration bus: one 16-bit register per transfer.
///
/// Implemented by [`I2cInterface`] and [`SpiInterface`].
pub trait Interface {
    /// The bus error type.
    type Error;

    /// Reads one register.
    ///
    /// # Errors
    ///
    /// Returns an error if the bus transfer fails.
    fn read(&mut self, address: u8) -> Result<u16, Self::Error>;

    /// Writes one register.
    ///
    /// # Errors
    ///
    /// Returns an error if the bus transfer fails.
    fn write(&mut self, address: u8, value: u16) -> Result<(), Self::Error>;
}

/// Async register access over a configuration bus: one 16-bit register per transfer.
///
/// Implemented by [`I2cInterface`] and [`SpiInterface`].
#[cfg(feature = "async")]
#[cfg_attr(docsrs, doc(cfg(feature = "async")))]
#[expect(
    async_fn_in_trait,
    reason = "single-threaded executors such as Embassy need no `Send` bound on the futures"
)]
pub trait AsyncInterface {
    /// The bus error type.
    type Error;

    /// Reads one register.
    async fn read(&mut self, address: u8) -> Result<u16, Self::Error>;

    /// Writes one register.
    async fn write(&mut self, address: u8, value: u16) -> Result<(), Self::Error>;
}

/// The three bytes of a register write: address, then the value big-endian `[datasheet]`.
fn write_frame(address: u8, value: u16) -> [u8; 3] {
    let [high, low] = value.to_be_bytes();
    [address, high, low]
}

/// The S5KM312CL on an I²C bus (up to 400 kHz) `[datasheet]`.
///
/// A read is a register address write, a repeated start and a two-byte read.
#[derive(Debug)]
pub struct I2cInterface<I2C> {
    /// The I²C bus.
    i2c: I2C,
    /// The 7-bit device address, `0x20` to `0x23`.
    address: u8,
}

impl<I2C> I2cInterface<I2C> {
    /// Creates an interface for a device at [`DEFAULT_DEVICE_ADDRESS`] (`0x20`).
    pub fn new(i2c: I2C) -> Self {
        Self::with_address(i2c, DEFAULT_DEVICE_ADDRESS)
    }

    /// Creates an interface for a device at the specified 7-bit address. Pins 27 and 28
    /// select `0x20` to `0x23` `[datasheet]`.
    pub fn with_address(i2c: I2C, address: u8) -> Self {
        Self { i2c, address }
    }

    /// Returns the I²C bus.
    pub fn release(self) -> I2C {
        self.i2c
    }
}

impl<I2C> Interface for I2cInterface<I2C>
where
    I2C: embedded_hal::i2c::I2c,
{
    type Error = I2C::Error;

    fn read(&mut self, address: u8) -> Result<u16, Self::Error> {
        let mut value = [0; 2];
        self.i2c.write_read(self.address, &[address], &mut value)?;
        Ok(u16::from_be_bytes(value))
    }

    fn write(&mut self, address: u8, value: u16) -> Result<(), Self::Error> {
        self.i2c.write(self.address, &write_frame(address, value))
    }
}

#[cfg(feature = "async")]
impl<I2C> AsyncInterface for I2cInterface<I2C>
where
    I2C: embedded_hal_async::i2c::I2c,
{
    type Error = I2C::Error;

    async fn read(&mut self, address: u8) -> Result<u16, Self::Error> {
        let mut value = [0; 2];
        self.i2c
            .write_read(self.address, &[address], &mut value)
            .await?;
        Ok(u16::from_be_bytes(value))
    }

    async fn write(&mut self, address: u8, value: u16) -> Result<(), Self::Error> {
        self.i2c
            .write(self.address, &write_frame(address, value))
            .await
    }
}

/// The S5KM312CL on a configuration SPI bus (mode 0, up to 2.08 Mbit/s) `[datasheet]`.
///
/// Pins 23 and 24 select the configuration interface at reset. This is a different SPI from
/// the data SPI, on which the chip is the master.
#[derive(Debug)]
pub struct SpiInterface<SPI> {
    /// The SPI device.
    spi: SPI,
}

impl<SPI> SpiInterface<SPI> {
    /// Creates an interface on the specified SPI device (bus plus chip select).
    pub fn new(spi: SPI) -> Self {
        Self { spi }
    }

    /// Returns the SPI device.
    pub fn release(self) -> SPI {
        self.spi
    }
}

impl<SPI> Interface for SpiInterface<SPI>
where
    SPI: embedded_hal::spi::SpiDevice,
{
    type Error = SPI::Error;

    fn read(&mut self, address: u8) -> Result<u16, Self::Error> {
        use embedded_hal::spi::Operation;
        let mut value = [0; 2];
        self.spi.transaction(&mut [
            Operation::Write(&[address | SPI_READ]),
            Operation::Read(&mut value),
        ])?;
        Ok(u16::from_be_bytes(value))
    }

    fn write(&mut self, address: u8, value: u16) -> Result<(), Self::Error> {
        self.spi.write(&write_frame(address & !SPI_READ, value))
    }
}

#[cfg(feature = "async")]
impl<SPI> AsyncInterface for SpiInterface<SPI>
where
    SPI: embedded_hal_async::spi::SpiDevice,
{
    type Error = SPI::Error;

    async fn read(&mut self, address: u8) -> Result<u16, Self::Error> {
        use embedded_hal_async::spi::Operation;
        let mut value = [0; 2];
        self.spi
            .transaction(&mut [
                Operation::Write(&[address | SPI_READ]),
                Operation::Read(&mut value),
            ])
            .await?;
        Ok(u16::from_be_bytes(value))
    }

    async fn write(&mut self, address: u8, value: u16) -> Result<(), Self::Error> {
        self.spi
            .write(&write_frame(address & !SPI_READ, value))
            .await
    }
}
