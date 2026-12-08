//! Packets of the data SPI: raw ADC samples, range FFT, Doppler FFT and Doppler FFT peaks.
//!
//! On the data SPI the chip is the master (mode 0, up to 16.67 Mbit/s) `[datasheet]`. The host
//! captures the bytes with an SPI slave peripheral, usually with DMA, and passes each packet to
//! [`Packet::parse`]. The driver does not own the data SPI.
//!
//! A packet is a sequence of 32-bit words, most significant byte first `[datasheet]`
//! (DS10006 Rev 1.6, section 8.2.1, tables 8-6 to 8-8):
//!
//! | Word | Raw and range FFT | Doppler FFT |
//! |---|---|---|
//! | header | `0xAA`, lane `[23:22]`, type `[21:20]`, chirp `[19:11]`, count `[10:0]` | `0xAA`, lane `[23:22]`, `0b11_1111`, frame `[15:0]` |
//! | data | real `[31:16]`, imaginary `[15:0]`, signed | 1024 words, same layout |
//! | tail | checksum `[31:16]`, lane `[15:14]`, type `[13:12]`, chirp `[11:8]`, `0x55` | checksum `[31:16]`, `0x5555` |
//!
//! Details beyond the datasheet:
//!
//! - The count field is `samples + 1`. The datasheet gives it 9 bits; 512-sample records use
//!   bit 9 too, so the parser reads 11 bits `[bench]`.
//! - The checksum is the 16-bit sum of all 16-bit halves of the data words `[bench]`.
//!
//! In interleaved mode both lanes share one wire, word by word. Separate the words of the
//! two lanes before parsing.
//!
//! Doppler FFT peak packets (table 8-9) always come on `SPI_MOSI_0` and carry both receivers:
//!
//! | Word | Doppler FFT peaks |
//! |---|---|
//! | header | `0xAA`, `0b01` `[23:22]`, `0b00` `[21:20]`, zeros, length `[5:0]` |
//! | data, 3 per peak | RX1 Doppler `[30:24]`, RX1 range `[22:16]`, RX2 Doppler `[14:8]`, RX2 range `[6:0]`; RX1 magnitude; RX2 magnitude |
//! | tail | checksum `[31:16]`, `0x4055` |
//!
//! The length field is the number of data words plus 1, like the count of raw packets
//! `[inferred]` (the datasheet's notes contradict each other; its maximum of 28 then means
//! nine peaks). The checksum is assumed to work as for the other packets `[inferred]`.

use num_complex::Complex;

/// The first byte of every packet header `[datasheet]`.
pub const HEADER_MARKER: u8 = 0xAA;

/// The number of data words in a Doppler FFT packet `[datasheet]`.
pub const DOPPLER_POINTS: usize = 1024;

/// The size of the header word plus the tail word, in bytes.
const FRAMING_BYTES: usize = 8;

/// The type field of a raw packet `[datasheet]`.
const TYPE_RAW: u32 = 0b10;

/// The type field of a range or Doppler FFT packet `[datasheet]`.
const TYPE_FFT: u32 = 0b11;

/// The type field of a Doppler FFT peak packet, whose lane field is `0b01` `[datasheet]`.
const TYPE_PEAKS: u32 = 0b00;

/// The number of data words per peak `[datasheet]`.
const WORDS_PER_PEAK: usize = 3;

/// The largest number of peaks in one packet: the length field is at most 28 `[datasheet]`,
/// so 27 data words `[inferred]`.
pub const MAX_PEAKS: usize = 9;

/// The kind of data in a packet.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum PacketKind {
    /// Down-sampled raw ADC samples of one chirp.
    Raw,
    /// Range FFT bins of one chirp.
    RangeFft,
    /// Doppler FFT points of one frame.
    DopplerFft,
    /// The strongest Doppler FFT points of one frame, for both receivers; see
    /// [`Packet::peaks`].
    DopplerPeaks,
}

/// One peak of the Doppler FFT map of one receiver.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Peak {
    /// The Doppler FFT index, 0 to 127.
    pub doppler: u8,
    /// The range FFT index, 0 to 127.
    pub range: u8,
    /// The magnitude of the Doppler FFT point.
    pub magnitude: u32,
}

/// One entry of a peak packet: the peak of each receiver at the same rank.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PeakPair {
    /// The peak of RX1.
    pub rx1: Peak,
    /// The peak of RX2.
    pub rx2: Peak,
}

/// The data lane: which output pin, and so which receiver, sent the packet.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Lane {
    /// `SPI_MOSI_0` (pin 27): RX1.
    Mosi0,
    /// `SPI_MOSI_1` (pin 28): RX2.
    Mosi1,
}

/// A reason why a packet was rejected.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum DataError {
    /// The header word is missing, does not start with [`HEADER_MARKER`], or has an unknown
    /// lane, type or count.
    Header,
    /// The packet length does not match the count in the header.
    Length,
    /// The tail word does not match the header.
    Tail,
    /// The checksum in the tail does not match the data.
    Checksum {
        /// The checksum in the tail.
        stored: u16,
        /// The checksum of the data.
        computed: u16,
    },
}

/// The fields of a header word.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct Header {
    /// The kind of data.
    kind: PacketKind,
    /// The data lane.
    lane: Lane,
    /// The chirp number in the frame, or the Doppler frame counter. 0 for peak packets.
    sequence: u16,
    /// The number of data words. Never 0; a multiple of 3 for peak packets.
    points: usize,
}

impl Header {
    /// Decodes a header word.
    fn decode(word: u32) -> Result<Self, DataError> {
        let [marker, ..] = word.to_be_bytes();
        if marker != HEADER_MARKER {
            return Err(DataError::Header);
        }

        match (word >> 22_u32) & 0b11 {
            lane @ (0 | 1) => Self::decode_chirp(word, lane),
            lane => Self::decode_doppler(word, lane),
        }
    }

    /// Decodes the header of a raw or range FFT packet.
    fn decode_chirp(word: u32, lane: u32) -> Result<Self, DataError> {
        let kind = match (word >> 20_u32) & 0b11 {
            TYPE_RAW => PacketKind::Raw,
            TYPE_FFT => PacketKind::RangeFft,
            TYPE_PEAKS if lane == 1 => return Self::decode_peaks(word),
            _ => return Err(DataError::Header),
        };

        let count = usize::try_from(word & 0x7FF).map_err(|_| DataError::Header)?;
        let points = count.checked_sub(1).filter(|points| *points > 0);
        Ok(Self {
            kind,
            lane: lane_of(lane),
            sequence: low_u16((word >> 11_u32) & 0x1FF),
            points: points.ok_or(DataError::Header)?,
        })
    }

    /// Decodes the header of a Doppler FFT peak packet: bits 19:6 are zero, and the length
    /// field holds the number of data words plus 1 `[inferred]`.
    fn decode_peaks(word: u32) -> Result<Self, DataError> {
        let count = usize::try_from(word & 0x3F).map_err(|_| DataError::Header)?;
        let points = count
            .checked_sub(1)
            .filter(|points| (1..=MAX_PEAKS * WORDS_PER_PEAK).contains(points))
            .filter(|points| points % WORDS_PER_PEAK == 0);
        if (word >> 6_u32) & 0x3FFF != 0 {
            return Err(DataError::Header);
        }

        Ok(Self {
            kind: PacketKind::DopplerPeaks,
            lane: Lane::Mosi0,
            sequence: 0,
            points: points.ok_or(DataError::Header)?,
        })
    }

    /// Decodes the header of a Doppler FFT packet.
    fn decode_doppler(word: u32, lane: u32) -> Result<Self, DataError> {
        if (word >> 16_u32) & 0x3F != 0x3F {
            return Err(DataError::Header);
        }

        Ok(Self {
            kind: PacketKind::DopplerFft,
            lane: lane_of(lane & 1),
            sequence: low_u16(word),
            points: DOPPLER_POINTS,
        })
    }

    /// The low 16 bits of the tail word that this header expects.
    fn expected_tail(&self) -> u16 {
        match self.kind {
            PacketKind::DopplerFft => return 0x5555,
            PacketKind::DopplerPeaks => return 0x4055,
            PacketKind::Raw | PacketKind::RangeFft => {}
        }

        let lane = match self.lane {
            Lane::Mosi0 => 0x0000,
            Lane::Mosi1 => 0x4000,
        };
        let kind = match self.kind {
            PacketKind::Raw => 0x2000,
            _ => 0x3000,
        };
        let chirp = (self.sequence & 0xF) << 8_u32;

        lane | kind | chirp | 0x55
    }

    /// The packet length in bytes, or `None` on overflow.
    fn packet_len(&self) -> Option<usize> {
        self.points.checked_mul(4)?.checked_add(FRAMING_BYTES)
    }
}

/// Converts a 1-bit lane field.
fn lane_of(bit: u32) -> Lane {
    if bit == 0 { Lane::Mosi0 } else { Lane::Mosi1 }
}

/// Returns the low 16 bits of a word.
fn low_u16(word: u32) -> u16 {
    let [_, _, high, low] = word.to_be_bytes();
    u16::from_be_bytes([high, low])
}

/// Reads a big-endian 32-bit word at a byte offset.
fn word_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let word: [u8; 4] = bytes.get(offset..end)?.try_into().ok()?;
    Some(u32::from_be_bytes(word))
}

/// Returns the length in bytes of the packet that starts with this header word.
///
/// Use it to frame a captured byte stream: read 4 bytes, then the rest of the packet.
///
/// # Errors
///
/// Returns [`DataError::Header`] if the header is not valid.
pub fn packet_len(header: [u8; 4]) -> Result<usize, DataError> {
    Header::decode(u32::from_be_bytes(header))?
        .packet_len()
        .ok_or(DataError::Header)
}

/// A checked packet of the data SPI. Borrows the captured bytes.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Packet<'a> {
    /// The decoded header.
    header: Header,
    /// The data words, 4 bytes each. Never empty.
    data: &'a [u8],
}

impl<'a> Packet<'a> {
    /// Checks a captured packet: header, length, tail and checksum.
    ///
    /// # Errors
    ///
    /// Returns [`DataError::Header`], [`DataError::Length`], [`DataError::Tail`] or
    /// [`DataError::Checksum`] for the first check that fails.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, DataError> {
        let header = Header::decode(word_at(bytes, 0).ok_or(DataError::Header)?)?;
        if header.packet_len() != Some(bytes.len()) {
            return Err(DataError::Length);
        }

        let tail_offset = bytes.len().saturating_sub(4);
        let tail = word_at(bytes, tail_offset).ok_or(DataError::Length)?;
        let [stored_high, stored_low, ..] = tail.to_be_bytes();
        if low_u16(tail) != header.expected_tail() {
            return Err(DataError::Tail);
        }

        let data = bytes.get(4..tail_offset).ok_or(DataError::Length)?;
        let stored = u16::from_be_bytes([stored_high, stored_low]);
        let computed = checksum(data);
        if stored != computed {
            return Err(DataError::Checksum { stored, computed });
        }

        Ok(Self { header, data })
    }

    /// Returns the kind of data.
    #[must_use]
    pub fn kind(&self) -> PacketKind {
        self.header.kind
    }

    /// Returns the data lane. Peak packets always come on [`Lane::Mosi0`].
    #[must_use]
    pub fn lane(&self) -> Lane {
        self.header.lane
    }

    /// Returns the chirp number in the frame (raw and range FFT, 9 bits) or the Doppler frame
    /// counter (16 bits). Returns 0 for peak packets, which carry no counter.
    #[must_use]
    pub fn sequence(&self) -> u16 {
        self.header.sequence
    }

    /// Returns the number of data words. Never 0. A peak packet holds a third as many peak
    /// pairs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.header.points
    }

    /// Returns `false`: a checked packet holds at least one sample.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Returns the samples as complex numbers: real (I) part from the high half, imaginary
    /// (Q) part from the low half of each data word. Yields nothing for peak packets; see
    /// [`peaks`](Self::peaks).
    pub fn samples(&self) -> impl Iterator<Item = Complex<i16>> + 'a {
        let data = if self.header.kind == PacketKind::DopplerPeaks {
            &[]
        } else {
            self.data
        };

        data.as_chunks::<4>().0.iter().map(|&[a, b, c, d]| {
            Complex::new(i16::from_be_bytes([a, b]), i16::from_be_bytes([c, d]))
        })
    }
}

impl Packet<'_> {
    /// Returns the peaks of a Doppler FFT peak packet, strongest first `[inferred]`. Yields
    /// nothing for other packets.
    pub fn peaks(&self) -> impl Iterator<Item = PeakPair> + '_ {
        let data = if self.header.kind == PacketKind::DopplerPeaks {
            self.data
        } else {
            &[]
        };

        let words = data.as_chunks::<4>().0;
        words.as_chunks::<WORDS_PER_PEAK>().0.iter().map(
            |&[[rx1_doppler, rx1_range, rx2_doppler, rx2_range], rx1, rx2]| PeakPair {
                rx1: Peak {
                    doppler: rx1_doppler & 0x7F,
                    range: rx1_range & 0x7F,
                    magnitude: u32::from_be_bytes(rx1),
                },
                rx2: Peak {
                    doppler: rx2_doppler & 0x7F,
                    range: rx2_range & 0x7F,
                    magnitude: u32::from_be_bytes(rx2),
                },
            },
        )
    }
}

/// Returns the 16-bit sum of all 16-bit big-endian halves `[bench]`.
#[must_use]
pub fn checksum(data: &[u8]) -> u16 {
    data.as_chunks::<2>()
        .0
        .iter()
        .map(|&half| u16::from_be_bytes(half))
        .fold(0, u16::wrapping_add)
}
