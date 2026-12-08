//! [`fake_bus`] adapters for the [`S5km312clModel`].

use crate::S5km312clModel;
use core::cell::RefCell;
use fake_bus::{I2cTarget, SpiTarget};

/// An I²C bus with a single [`S5km312clModel`] attached.
pub type FakeI2c<'a> = fake_bus::FakeI2c<&'a RefCell<S5km312clModel>>;

/// An SPI device (bus plus chip select) with a [`S5km312clModel`] attached. Every
/// transaction is one chip-select cycle.
pub type FakeSpi<'a> = fake_bus::FakeSpi<'a, S5km312clModel>;

impl I2cTarget for S5km312clModel {
    fn address(&self) -> u8 {
        S5km312clModel::address(self)
    }

    fn start(&mut self, is_read: bool) -> bool {
        self.i2c_start(is_read)
    }

    fn write(&mut self, byte: u8) -> bool {
        self.i2c_write(byte)
    }

    fn read(&mut self) -> u8 {
        self.i2c_read()
    }
}

impl SpiTarget for S5km312clModel {
    fn select(&mut self) {
        self.spi_select();
    }

    fn transfer(&mut self, mosi: u8) -> u8 {
        self.spi_transfer(mosi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fake_bus::embedded_hal::i2c::I2c;
    use fake_bus::embedded_hal::spi::{Operation, SpiDevice};

    /// Test: an I²C write then a read with repeated start returns the value, big-endian.
    #[test]
    fn i2c_write_then_read() {
        let model = RefCell::new(S5km312clModel::new());
        let mut bus = FakeI2c::new(&model);
        bus.write(0x20, &[0x53, 0x0A, 0x02]).unwrap();

        let mut value = [0; 2];
        bus.write_read(0x20, &[0x53], &mut value).unwrap();
        assert_eq!(value, [0x0A, 0x02]);
        assert_eq!(model.borrow().writes(), &[(0x53, 0x0A02)]);
    }

    /// Test: an SPI read returns the chip ID after the read bit and address.
    #[test]
    fn spi_read_chip_id() {
        let model = RefCell::new(S5km312clModel::new());
        let mut spi = FakeSpi::new(&model);
        let mut value = [0; 2];
        spi.transaction(&mut [Operation::Write(&[0x80]), Operation::Read(&mut value)])
            .unwrap();
        assert_eq!(u16::from_be_bytes(value), crate::MODEL_CHIP_ID);
    }

    /// Test: an SPI write stores the value.
    #[test]
    fn spi_write() {
        let model = RefCell::new(S5km312clModel::new());
        let mut spi = FakeSpi::new(&model);
        spi.write(&[0x44, 0x00, 0x40]).unwrap();
        assert_eq!(model.borrow().register(0x44), 0x0040);
    }

    /// Test: waveform writes while the sweep generator runs are counted.
    #[test]
    fn counts_unlatched_writes() {
        let model = RefCell::new(S5km312clModel::new());
        let mut bus = FakeI2c::new(&model);
        bus.write(0x20, &[0x44, 0x00, 0x40]).unwrap();
        assert_eq!(model.borrow().unlatched_writes(), 0);

        bus.write(0x20, &[0x40, 0x02, 0x07]).unwrap();
        bus.write(0x20, &[0x44, 0x00, 0x20]).unwrap();
        assert_eq!(model.borrow().unlatched_writes(), 1);
    }
}
