//! Golden packets of the data SPI, built by hand from the datasheet tables 8-6 to 8-8.

use num_complex::Complex;
use s5km312cl::data::{DataError, Lane, Packet, PacketKind, checksum, packet_len};

/// Builds a packet from a header word, data words and the low half of the tail word. The
/// checksum is the 16-bit sum of the data halves.
fn packet(header: u32, data: &[u32], tail_low: u16) -> Vec<u8> {
    let data_bytes: Vec<u8> = data.iter().flat_map(|word| word.to_be_bytes()).collect();
    let sum = checksum(&data_bytes);

    let mut bytes = header.to_be_bytes().to_vec();
    bytes.extend_from_slice(&data_bytes);
    bytes.extend_from_slice(&sum.to_be_bytes());
    bytes.extend_from_slice(&tail_low.to_be_bytes());
    bytes
}

/// A raw packet on MOSI1, chirp 18, two samples: count field 3.
fn raw_packet() -> Vec<u8> {
    // 0xAA, lane 0b01, type 0b10, chirp 18 (0x9000 after the shift by 11), count 3.
    let header = 0xAA60_9003;
    // Lane 0b01, type 0b10, chirp 18 & 0xF = 2, then 0x55.
    let tail = 0x6255;
    packet(header, &[0x0001_FFFF, 0x8000_7FFF], tail)
}

/// Test: a raw packet decodes kind, lane, chirp and the signed I/Q samples.
#[test]
fn raw_packet_decodes() {
    let bytes = raw_packet();
    let packet = Packet::parse(&bytes).unwrap();
    assert_eq!(packet.kind(), PacketKind::Raw);
    assert_eq!(packet.lane(), Lane::Mosi1);
    assert_eq!(packet.sequence(), 18);
    assert_eq!(packet.len(), 2);
    assert_eq!(
        packet.samples().collect::<Vec<_>>(),
        [Complex::new(1, -1), Complex::new(i16::MIN, i16::MAX)]
    );
}

/// Test: `packet_len` frames a stream from the header alone.
#[test]
fn packet_len_from_header() {
    let bytes = raw_packet();
    let header: [u8; 4] = bytes[..4].try_into().unwrap();
    assert_eq!(packet_len(header), Ok(bytes.len()));
}

/// Test: a 512-sample record uses bit 9 of the count field `[bench]`.
#[test]
fn count_uses_bit_nine() {
    let data = vec![0x0001_0002; 512];
    // 0xAA, lane 0b00, type 0b11, chirp 0, count 513 = 0x201.
    let header = 0xAA30_0201;
    let packet_bytes = packet(header, &data, 0x3055);
    let packet = Packet::parse(&packet_bytes).unwrap();
    assert_eq!(packet.kind(), PacketKind::RangeFft);
    assert_eq!(packet.lane(), Lane::Mosi0);
    assert_eq!(packet.len(), 512);
}

/// Test: a Doppler packet has 1024 points, the frame counter and the `0x5555` tail.
#[test]
fn doppler_packet_decodes() {
    let data = vec![0xFFFE_0003; 1024];
    // 0xAA, lane 0b11, 0b11_1111, frame counter 0x1234.
    let header = 0xAAFF_1234;
    let bytes = packet(header, &data, 0x5555);
    let packet = Packet::parse(&bytes).unwrap();
    assert_eq!(packet.kind(), PacketKind::DopplerFft);
    assert_eq!(packet.lane(), Lane::Mosi1);
    assert_eq!(packet.sequence(), 0x1234);
    assert_eq!(packet.samples().next(), Some(Complex::new(-2, 3)));
}

/// Test: corrupt packets are rejected with the failing check.
#[test]
fn corrupt_packets() {
    let good = raw_packet();

    let mut bad_marker = good.clone();
    bad_marker[0] = 0xAB;
    assert_eq!(Packet::parse(&bad_marker), Err(DataError::Header));

    assert_eq!(
        Packet::parse(&good[..good.len() - 1]),
        Err(DataError::Length)
    );

    let mut bad_tail = good.clone();
    let last = bad_tail.len() - 1;
    bad_tail[last] = 0x54;
    assert_eq!(Packet::parse(&bad_tail), Err(DataError::Tail));

    let mut bad_data = good.clone();
    bad_data[5] ^= 0x01;
    assert!(matches!(
        Packet::parse(&bad_data),
        Err(DataError::Checksum { .. })
    ));
}
