//! Golden packets of the data SPI, built by hand from the datasheet tables 8-6 to 8-9.

use num_complex::Complex;
use s5km312cl::data::{DataError, Lane, Packet, PacketKind, Peak, PeakPair, checksum, packet_len};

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

/// Test: a peak packet with two peaks decodes the indices and magnitudes of both receivers.
#[test]
fn peak_packet_decodes() {
    let data = [
        // RX1 Doppler 5, range 9; RX2 Doppler 0x7F, range 1; bit 7 of each byte is ignored.
        0x0509_FF81,
        0x0001_0000,
        0x0000_0200,
        // Second peak: RX1 Doppler 3, range 4; RX2 Doppler 6, range 7.
        0x0304_0607,
        0x0000_0010,
        0xFFFF_FFFF,
    ];
    // 0xAA, lane 0b01, type 0b00, length 6 + 1 = 7.
    let header = 0xAA40_0007;
    let bytes = packet(header, &data, 0x4055);
    let packet = Packet::parse(&bytes).unwrap();

    assert_eq!(packet.kind(), PacketKind::DopplerPeaks);
    assert_eq!(packet.lane(), Lane::Mosi0);
    assert_eq!(packet.len(), 6);
    assert_eq!(packet.samples().count(), 0, "peak packets have no samples");
    assert_eq!(
        Packet::parse(&bytes).unwrap().peaks().count(),
        2,
        "the peaks outlive the packet"
    );
    assert_eq!(
        packet.peaks().collect::<Vec<_>>(),
        [
            PeakPair {
                rx1: Peak {
                    doppler: 5,
                    range: 9,
                    magnitude: 0x0001_0000
                },
                rx2: Peak {
                    doppler: 0x7F,
                    range: 1,
                    magnitude: 0x200
                },
            },
            PeakPair {
                rx1: Peak {
                    doppler: 3,
                    range: 4,
                    magnitude: 0x10
                },
                rx2: Peak {
                    doppler: 6,
                    range: 7,
                    magnitude: u32::MAX
                },
            },
        ]
    );
}

/// Test: a peak header with a length that is not 3 peaks' worth plus 1, or above the
/// datasheet maximum of 28, is rejected; other packets have no peaks.
#[test]
fn peak_header_limits() {
    for length in [0, 1, 3, 31, 0x3F] {
        let header = 0xAA40_0000_u32 | length;
        assert_eq!(
            packet_len(header.to_be_bytes()),
            Err(DataError::Header),
            "{length}"
        );
    }

    assert_eq!(
        packet_len(0xAA40_001C_u32.to_be_bytes()),
        Ok(4 + 27 * 4 + 4)
    );
    assert_eq!(
        packet_len(0xAA40_0107_u32.to_be_bytes()),
        Err(DataError::Header),
        "bits 19:6"
    );
    assert_eq!(Packet::parse(&raw_packet()).unwrap().peaks().count(), 0);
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
