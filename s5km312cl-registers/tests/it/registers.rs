//! Round trips and addresses of the typed registers.

use proptest::prelude::*;
use s5km312cl_registers::prelude::*;
use s5km312cl_registers::*;

/// Asserts that every 16-bit value survives a round trip through the register type.
fn round_trip<R: Register + PartialEq + core::fmt::Debug>(value: u16) {
    let register = R::from(value);
    assert_eq!(register.to_bits(), value, "to_bits keeps every bit");
    assert_eq!(R::from_bits(value), register, "from_bits matches From");
    let back: u16 = register.into();
    assert_eq!(back, value, "Into keeps every bit");
}

proptest! {
    /// Test: every typed register keeps all 16 bits.
    #[test]
    fn every_register_keeps_all_bits(value: u16) {
        round_trip::<OutputType>(value);
        round_trip::<Sampling>(value);
        round_trip::<RawSize>(value);
        round_trip::<RunControl>(value);
        round_trip::<PowerControl>(value);
        round_trip::<ChirpsPerFrame>(value);
        round_trip::<RxPaths>(value);
        round_trip::<AdcEnable>(value);
        round_trip::<Lna>(value);
        round_trip::<TxState>(value);
    }
}

/// Test: the typed registers sit at their addresses, as the hardware-registers address too.
#[test]
fn addresses() {
    fn address<R: Register>() -> (u8, u8) {
        (
            R::ADDRESS.addr(),
            *<R as hardware_registers::Register<RegisterAddress8, R2>>::REGISTER_ADDRESS,
        )
    }

    assert_eq!(address::<OutputType>(), (0x01, 0x01));
    assert_eq!(address::<Sampling>(), (0x02, 0x02));
    assert_eq!(address::<RawSize>(), (0x04, 0x04));
    assert_eq!(address::<RunControl>(), (0x40, 0x40));
    assert_eq!(address::<PowerControl>(), (0x41, 0x41));
    assert_eq!(address::<ChirpsPerFrame>(), (0x44, 0x44));
    assert_eq!(address::<RxPaths>(), (0x66, 0x66));
    assert_eq!(address::<AdcEnable>(), (0x67, 0x67));
    assert_eq!(address::<Lna>(), (0x6E, 0x6E));
    assert_eq!(address::<TxState>(), (0x72, 0x72));
}

/// Test: registers are big-endian and 16 bits wide.
#[test]
fn byte_order_and_size() {
    assert_eq!(
        <RunControl as HardwareRegister<R2>>::BYTE_ORDER,
        hardware_registers::ByteOrder::BigEndian
    );
    assert_eq!(<RunControl as HardwareRegister<R2>>::SIZE_BITS, 16);
}

/// Test: the field layouts decode the vendor values.
#[test]
fn vendor_values_decode() {
    assert!(RunControl::HOLD.hold());
    assert!(!RunControl::RUN.hold());
    assert!(OutputType::RAW.ds_raw() && !OutputType::RAW.range_fft());
    assert!(OutputType::RANGE_FFT.range_fft() && !OutputType::RANGE_FFT.ds_raw());
    assert!(!PowerControl::AUTO_LOW_POWER.keep_on());
    assert!(PowerControl::ALWAYS_ON.keep_on());
    assert!(Lna::STOCK.rx1() && Lna::STOCK.rx2());

    let sampling = Sampling::from_bits(0x103C);
    assert_eq!(sampling.offset(), 60);
    assert_eq!(sampling.step(), SampleStep::Two);
    assert_eq!(
        RawSize::from_bits(0x030C).size_code(),
        SampleCount::S512.code()
    );
}

/// Test: the stock table starts with the stop sequence and holds the sweep generator.
#[test]
fn stock_table_shape() {
    assert_eq!(STOCK_CONFIG.len(), 75);
    assert_eq!(STOCK_CONFIG.first(), Some(&(0x40, 0x4207)));
    assert!(STOCK_CONFIG.iter().all(|&(address, _)| address < 0x80));
    assert!(STOCK_CONFIG.contains(&(0x76, 0x0021)), "RX constant is set");
}
