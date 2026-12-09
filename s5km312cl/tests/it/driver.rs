//! Driver tests against the behavioral model.

use core::cell::RefCell;
use s5km312cl::registers::{OutputType, RunControl};
use s5km312cl::{
    Error, RunConfig, RxGain, S5km312cl, STOCK_CONFIG, STOP_SEQUENCE, TxPower, Waveform,
    WaveformError,
};
use s5km312cl_sim::{FakeI2c, FakeSpi, MODEL_CHIP_ID, S5km312clModel};

/// Test: a register read returns the big-endian value.
#[test]
fn read_register() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new(FakeI2c::new(&model));
    assert_eq!(radar.read_register(0x00).unwrap(), MODEL_CHIP_ID);
    assert!(radar.read::<RunControl>().unwrap().hold());
}

/// Test: stop writes the vendor stop sequence in order.
#[test]
fn stop_writes_the_sequence() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new(FakeI2c::new(&model));
    radar.stop().unwrap();
    assert_eq!(model.borrow().writes(), &STOP_SEQUENCE);
    assert!(model.borrow().is_held());
}

/// Test: `init_stock` writes the stock table and leaves the sweep generator on hold.
#[test]
fn init_stock_writes_the_table() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new(FakeI2c::new(&model));
    radar.init_stock().unwrap();
    assert_eq!(model.borrow().writes(), &STOCK_CONFIG);
    assert!(model.borrow().is_held());
    assert_eq!(model.borrow().unlatched_writes(), 0);
}

/// Test: the start sequence matches the stock post-SPI writes `[stock]`.
#[test]
fn start_writes_the_stock_sequence() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new(FakeI2c::new(&model));
    radar.start(&RunConfig::STOCK).unwrap();
    assert_eq!(
        model.borrow().writes(),
        &[
            (0x72, 0x0653),
            (0x67, 0x1E40),
            (0x01, 0x8222),
            (0x41, 0xC844),
            (0x40, 0x0207)
        ]
    );
    assert!(!model.borrow().is_held());
}

/// Test: the stock waveform encodes to the same values as the stock table.
#[test]
fn stock_waveform_matches_the_stock_table() {
    let writes = Waveform::STOCK.encode().unwrap();
    for (address, value) in writes {
        let stock = STOCK_CONFIG
            .iter()
            .rev()
            .find(|(stock_address, _)| *stock_address == address)
            .map(|&(_, value)| value);
        assert_eq!(stock, Some(value), "register {address:#04X}");
    }
}

/// Test: `apply_waveform` holds the generator first and makes no write while it runs.
#[test]
fn apply_waveform_holds_first() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new(FakeI2c::new(&model));
    radar.init_stock().unwrap();
    radar.start(&RunConfig::STOCK).unwrap();
    model.borrow_mut().clear_writes();

    radar.apply_waveform(&Waveform::STOCK).unwrap();
    assert_eq!(model.borrow().writes().first(), Some(&(0x40, 0x4207)));
    assert_eq!(model.borrow().unlatched_writes(), 0);

    radar.start(&RunConfig::STOCK).unwrap();
    assert!(!model.borrow().is_held());
}

/// Test: a waveform outside the band is rejected without a bus access.
#[test]
fn out_of_band_waveform_is_rejected() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new(FakeI2c::new(&model));
    let wide = Waveform {
        bandwidth_hz: 300_000_000,
        ..Waveform::STOCK
    };
    let low = Waveform {
        start_hz: 23_990_000_000,
        ..Waveform::STOCK
    };

    assert_eq!(
        radar.apply_waveform(&wide),
        Err(Error::Waveform(WaveformError::OutOfBand))
    );
    assert_eq!(
        radar.apply_waveform(&low),
        Err(Error::Waveform(WaveformError::OutOfBand))
    );
    assert_eq!(model.borrow().writes(), &[]);
}

/// Test: the timing, chirp and sample window rules reject broken waveforms.
#[test]
fn waveform_rules() {
    let short_ramp = Waveform {
        ramp_up_us: 100,
        ..Waveform::STOCK
    };
    let no_chirps = Waveform {
        chirps_per_frame: 0,
        ..Waveform::STOCK
    };
    let early_window = Waveform {
        sample_offset: 40,
        ..Waveform::STOCK
    };
    let tiny_bandwidth = Waveform {
        bandwidth_hz: 1_000,
        ..Waveform::STOCK
    };

    assert_eq!(short_ramp.encode(), Err(WaveformError::Timing));
    assert_eq!(no_chirps.encode(), Err(WaveformError::Chirps));
    assert_eq!(early_window.encode(), Err(WaveformError::SampleWindow));
    assert_eq!(tiny_bandwidth.encode(), Err(WaveformError::Bandwidth));
}

/// Test: typed writes reach the register over SPI.
#[test]
fn spi_typed_write() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new_spi(FakeSpi::new(&model));
    radar.write(OutputType::RANGE_FFT).unwrap();
    assert_eq!(model.borrow().register(0x01), 0x8E24);
    assert_eq!(radar.read::<OutputType>().unwrap(), OutputType::RANGE_FFT);
}

/// Test: the async driver runs the same sequences.
#[cfg(feature = "async")]
#[test]
fn async_driver() {
    let model = RefCell::new(S5km312clModel::new());
    let mut radar = s5km312cl::asynch::S5km312cl::new(FakeI2c::new(&model));
    embassy_futures::block_on(async {
        radar.init_stock().await.unwrap();
        radar.apply_waveform(&Waveform::STOCK).await.unwrap();
        radar.start(&RunConfig::STOCK).await.unwrap();
    });
    assert!(!model.borrow().is_held());
    assert_eq!(model.borrow().unlatched_writes(), 0);
}

/// Test: the default gain and power presets are the values of the stock table, and the
/// driver writes them in order; they apply while running, so none is unlatched.
#[test]
fn rf_presets_match_the_stock_table() {
    for write in RxGain::default()
        .writes()
        .iter()
        .chain(&TxPower::default().writes())
    {
        assert!(
            STOCK_CONFIG.contains(write),
            "{write:04X?} not in the stock table"
        );
    }

    let model = RefCell::new(S5km312clModel::new());
    let mut radar = S5km312cl::new(FakeI2c::new(&model));
    radar.start(&RunConfig::STOCK).unwrap();
    radar.set_rx_gain(RxGain::Db19_8).unwrap();
    radar.set_tx_power(TxPower::DbmMinus2).unwrap();

    let model = model.borrow();
    let writes = &model.writes()[5..];
    assert_eq!(writes[..5], RxGain::Db19_8.writes());
    assert_eq!(writes[5..], TxPower::DbmMinus2.writes());
    assert_eq!(model.unlatched_writes(), 0);
}

/// Test: one range bin of the stock waveform over a 512-point FFT is about 0.752 m, and the
/// bins narrow as the FFT grows.
#[test]
fn stock_range_per_bin() {
    let bin = Waveform::STOCK.range_per_bin_m(512);
    assert!((bin - 0.752_f64).abs() < 0.005_f64, "{bin}");
    assert!((Waveform::STOCK.range_per_bin_m(1024) - bin / 2.0_f64).abs() < 1e-9_f64);
    assert!(Waveform::STOCK.range_per_bin_m(0).is_infinite());
}
