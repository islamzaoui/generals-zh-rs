//! Behavioural tests for the save/load/CRC transfer layer.

use sage_core::{AsciiString, UnicodeString};

use super::{Coord3D, Snapshot, Xfer, XferCrc, XferError, XferExt, XferLoad, XferSave};

pub(super) fn save_with(write: impl FnOnce(&mut XferSave)) -> Vec<u8> {
    let mut saver = XferSave::new();
    saver.open("test").unwrap();
    write(&mut saver);
    saver.finish().unwrap()
}

pub(super) fn load_from(bytes: &[u8]) -> XferLoad {
    let mut loader = XferLoad::from_bytes(bytes);
    loader.open("test").unwrap();
    loader
}

#[test]
fn fixed_width_values_are_written_little_endian() {
    let bytes = save_with(|xfer| {
        xfer.xfer_int(&mut -2).unwrap();
        xfer.xfer_unsigned_short(&mut 0x1234).unwrap();
        xfer.xfer_bool(&mut true).unwrap();
        xfer.xfer_real(&mut 1.5).unwrap();
    });

    let mut expected = Vec::new();
    expected.extend_from_slice(&(-2_i32).to_le_bytes());
    expected.extend_from_slice(&0x1234_u16.to_le_bytes());
    expected.push(1);
    expected.extend_from_slice(&1.5_f32.to_le_bytes());
    assert_eq!(bytes, expected);
}

#[test]
fn values_round_trip_through_a_load() {
    let bytes = save_with(|xfer| {
        xfer.xfer_int(&mut -7).unwrap();
        let mut large = 1_i64 << 40;
        xfer.xfer_int64(&mut large).unwrap();
        let mut maximum = u32::MAX;
        xfer.xfer_unsigned_int(&mut maximum).unwrap();
        xfer.xfer_short(&mut -300).unwrap();
        xfer.xfer_double(&mut -0.25).unwrap();
        let mut smallest = f32::MIN;
        xfer.xfer_real(&mut smallest).unwrap();
        xfer.xfer_bool(&mut false).unwrap();
    });

    let mut loader = load_from(&bytes);
    let mut int = 0;
    let mut long = 0;
    let mut unsigned = 0;
    let mut short = 0;
    let mut double = 0.0;
    let mut real = 0.0;
    let mut boolean = true;
    loader.xfer_int(&mut int).unwrap();
    loader.xfer_int64(&mut long).unwrap();
    loader.xfer_unsigned_int(&mut unsigned).unwrap();
    loader.xfer_short(&mut short).unwrap();
    loader.xfer_double(&mut double).unwrap();
    loader.xfer_real(&mut real).unwrap();
    loader.xfer_bool(&mut boolean).unwrap();

    assert_eq!(int, -7);
    assert_eq!(long, 1_i64 << 40);
    assert_eq!(unsigned, u32::MAX);
    assert_eq!(short, -300);
    assert_eq!(double, -0.25);
    assert_eq!(real, f32::MIN);
    assert!(!boolean);
    assert!(loader.at_end());
}

#[test]
fn blocks_back_patch_their_payload_sizes() {
    let bytes = save_with(|xfer| {
        xfer.begin_block().unwrap();
        xfer.xfer_int(&mut 5).unwrap();
        xfer.begin_block().unwrap();
        xfer.xfer_int(&mut 6).unwrap();
        xfer.end_block().unwrap();
        xfer.xfer_int(&mut 7).unwrap();
        xfer.end_block().unwrap();
    });

    let mut expected = Vec::new();
    expected.extend_from_slice(&16_i32.to_le_bytes());
    expected.extend_from_slice(&5_i32.to_le_bytes());
    expected.extend_from_slice(&4_i32.to_le_bytes());
    expected.extend_from_slice(&6_i32.to_le_bytes());
    expected.extend_from_slice(&7_i32.to_le_bytes());
    assert_eq!(bytes, expected);

    let mut loader = load_from(&bytes);
    assert_eq!(loader.begin_block().unwrap(), 16);
    let mut value = 0;
    loader.xfer_int(&mut value).unwrap();
    assert_eq!(value, 5);
    assert_eq!(loader.begin_block().unwrap(), 4);
    loader.xfer_int(&mut value).unwrap();
    assert_eq!(value, 6);
    loader.end_block().unwrap();
    loader.xfer_int(&mut value).unwrap();
    assert_eq!(value, 7);
    loader.end_block().unwrap();
}

#[test]
fn an_unclosed_block_is_rejected_by_finish() {
    let mut saver = XferSave::new();
    saver.open("test").unwrap();
    saver.begin_block().unwrap();
    assert_eq!(saver.finish(), Err(XferError::BeginEndMismatch));

    let mut balanced = XferSave::new();
    balanced.open("test").unwrap();
    balanced.end_block().unwrap_err();
}

#[test]
fn skip_pads_the_stream_with_zeros() {
    let bytes = save_with(|xfer| {
        xfer.xfer_byte(&mut 1).unwrap();
        xfer.skip(3).unwrap();
        xfer.xfer_byte(&mut 2).unwrap();
    });
    assert_eq!(bytes, [1, 0, 0, 0, 2]);
}

#[test]
fn closed_transfers_reject_io() {
    let mut saver = XferSave::new();
    assert_eq!(saver.xfer_byte(&mut 1), Err(XferError::FileNotOpen));
    saver.open("test").unwrap();
    assert_eq!(saver.open("again"), Err(XferError::FileAlreadyOpen));
    saver.close().unwrap();
    assert_eq!(saver.close(), Err(XferError::FileNotOpen));

    let mut loader = XferLoad::from_bytes(&[1, 2]);
    assert_eq!(loader.xfer_byte(&mut 0), Err(XferError::FileNotOpen));
    loader.open("test").unwrap();
    loader.close().unwrap();
    assert_eq!(loader.close(), Err(XferError::FileNotOpen));
}

#[test]
fn reading_past_the_end_reports_a_read_error() {
    let mut loader = load_from(&[1, 2, 3]);
    let mut value = 0;
    assert_eq!(loader.xfer_int(&mut value), Err(XferError::ReadError));
    loader.skip(2).unwrap();
    assert_eq!(
        loader.xfer_unsigned_short(&mut 0),
        Err(XferError::ReadError)
    );
    assert_eq!(loader.skip(-1), Err(XferError::SkipError));
}

#[test]
fn version_markers_reject_newer_versions() {
    let mut saver = XferSave::new();
    saver.open("test").unwrap();
    let mut version = 2_u8;
    assert_eq!(
        saver.xfer_version(&mut version, 1),
        Err(XferError::InvalidVersion {
            version: 2,
            current: 1
        })
    );

    let mut loader = load_from(&[1]);
    let mut restored = 0_u8;
    loader.xfer_version(&mut restored, 1).unwrap();
    assert_eq!(restored, 1);
}

#[test]
fn strings_round_trip_with_a_length_header() {
    let bytes = save_with(|xfer| {
        let mut ascii = AsciiString::from("Alpha");
        let mut unicode = UnicodeString::from("Café");
        xfer.xfer_ascii_string(&mut ascii).unwrap();
        xfer.xfer_unicode_string(&mut unicode).unwrap();
    });
    assert_eq!(bytes[0], 5);
    assert_eq!(&bytes[1..6], b"Alpha");
    assert_eq!(bytes[6], 4);

    let mut loader = load_from(&bytes);
    let mut ascii = AsciiString::new();
    let mut unicode = UnicodeString::new();
    loader.xfer_ascii_string(&mut ascii).unwrap();
    loader.xfer_unicode_string(&mut unicode).unwrap();
    assert_eq!(ascii.to_string(), "Alpha");
    assert_eq!(unicode.to_string(), "Café");
}

#[test]
fn strings_longer_than_the_length_header_are_rejected() {
    let mut saver = XferSave::new();
    saver.open("test").unwrap();
    let mut long = AsciiString::from("x".repeat(256));
    assert!(matches!(
        saver.xfer_ascii_string(&mut long),
        Err(XferError::StringError { length: 256, .. })
    ));
}
#[test]
fn crc_folds_words_with_the_upstream_rolling_hash() {
    let mut crc = XferCrc::new();
    crc.open("test").unwrap();
    let mut words = [0x0403_0201_u32.to_le_bytes(), 0x0807_0605_u32.to_le_bytes()].concat();
    crc.xfer_implementation(&mut words).unwrap();
    assert_eq!(crc.crc(), 0x100D_0A07);

    let mut single = XferCrc::new();
    single.open("test").unwrap();
    single.xfer_byte(&mut 1).unwrap();
    assert_eq!(single.crc(), 1);

    let mut tail = XferCrc::new();
    tail.open("test").unwrap();
    tail.xfer_implementation(&mut [2, 3, 4]).unwrap();
    assert_eq!(tail.crc(), 0x0004_0302);
}

#[test]
fn crc_is_stable_and_sensitive_to_content() {
    let mut first = XferCrc::new();
    first.open("test").unwrap();
    first.xfer_int(&mut 12).unwrap();
    first.xfer_int(&mut 34).unwrap();
    let expected = first.crc();

    let mut second = XferCrc::new();
    second.open("test").unwrap();
    second.xfer_int(&mut 12).unwrap();
    second.xfer_int(&mut 34).unwrap();
    assert_eq!(second.crc(), expected);

    let mut different = XferCrc::new();
    different.open("test").unwrap();
    different.xfer_int(&mut 12).unwrap();
    different.xfer_int(&mut 35).unwrap();
    assert_ne!(different.crc(), expected);

    // Reopening resets the accumulator.
    let mut reopened = XferCrc::new();
    reopened.open("test").unwrap();
    reopened.open("test").unwrap();
    assert_eq!(reopened.crc(), 0);
}

struct TestSnapshot {
    count: i32,
    coord: Coord3D,
    name: AsciiString,
    post_processed: bool,
}

impl TestSnapshot {
    fn new() -> Self {
        Self {
            count: 0,
            coord: Coord3D::default(),
            name: AsciiString::new(),
            post_processed: false,
        }
    }
}

impl Snapshot for TestSnapshot {
    fn crc(&mut self, xfer: &mut dyn Xfer) -> Result<(), XferError> {
        xfer.xfer_int(&mut self.count)?;
        xfer.xfer_coord3d(&mut self.coord)
    }

    fn xfer(&mut self, xfer: &mut dyn Xfer) -> Result<(), XferError> {
        xfer.xfer_int(&mut self.count)?;
        xfer.xfer_coord3d(&mut self.coord)?;
        xfer.xfer_ascii_string(&mut self.name)
    }

    fn load_post_process(&mut self) -> Result<(), XferError> {
        self.post_processed = true;
        Ok(())
    }
}

#[test]
fn snapshots_dispatch_by_transfer_mode() {
    let source = TestSnapshot {
        count: 3,
        coord: Coord3D {
            x: 0.5,
            y: -1.0,
            z: 2.0,
        },
        name: AsciiString::from("Unit"),
        post_processed: false,
    };

    let mut saver = XferSave::new();
    saver.open("test").unwrap();
    let mut snapshot = TestSnapshot {
        count: source.count,
        coord: source.coord,
        name: source.name.clone(),
        post_processed: false,
    };
    saver.xfer_snapshot(&mut snapshot).unwrap();
    let bytes = saver.finish().unwrap();

    let mut loader = load_from(&bytes);
    let mut restored = TestSnapshot::new();
    loader.xfer_snapshot(&mut restored).unwrap();
    assert_eq!(restored.count, 3);
    assert_eq!(restored.coord, source.coord);
    assert_eq!(restored.name.to_string(), "Unit");
    assert!(!restored.post_processed);

    // CRC mode hashes the light subset only, so the name does not affect the checksum.
    let mut crc = XferCrc::new();
    crc.open("test").unwrap();
    crc.xfer_snapshot(&mut snapshot).unwrap();
    let mut other = TestSnapshot::new();
    other.count = snapshot.count;
    other.coord = snapshot.coord;
    other.name = AsciiString::from("Different");
    let mut other_crc = XferCrc::new();
    other_crc.open("test").unwrap();
    other_crc.xfer_snapshot(&mut other).unwrap();
    assert_eq!(other_crc.crc(), crc.crc());
}
