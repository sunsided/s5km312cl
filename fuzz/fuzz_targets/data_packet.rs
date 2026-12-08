//! Fuzzes the data SPI packet parser: no input may panic, and an accepted packet must be
//! consistent with its own length.
#![no_main]

use libfuzzer_sys::fuzz_target;
use s5km312cl::data::{Packet, packet_len};

fuzz_target!(|bytes: &[u8]| {
    if let Ok(packet) = Packet::parse(bytes) {
        let samples = packet.samples().count();
        let peaks = packet.peaks().count();
        assert_eq!(
            samples + 3 * peaks,
            packet.len(),
            "one sample per data word, or three words per peak"
        );
        assert!(samples == 0 || peaks == 0, "samples or peaks, not both");
        let header: [u8; 4] = bytes[..4].try_into().unwrap();
        assert_eq!(
            packet_len(header),
            Ok(bytes.len()),
            "the header frames the packet"
        );
    }
});
