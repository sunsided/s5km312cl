//! Fuzzes the data SPI packet parser: no input may panic, and an accepted packet must be
//! consistent with its own length.
#![no_main]

use libfuzzer_sys::fuzz_target;
use s5km312cl::data::{Packet, packet_len};

fuzz_target!(|bytes: &[u8]| {
    if let Ok(packet) = Packet::parse(bytes) {
        assert_eq!(
            packet.samples().count(),
            packet.len(),
            "one sample per data word"
        );
        let header: [u8; 4] = bytes[..4].try_into().unwrap();
        assert_eq!(
            packet_len(header),
            Ok(bytes.len()),
            "the header frames the packet"
        );
    }
});
