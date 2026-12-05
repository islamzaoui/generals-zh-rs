//! Tests for the composite and registry-named transfers.

use sage_math::Matrix3D;

use super::tests::{load_from, save_with};
use super::{
    Coord3D, NameSource, ObjectId, UPGRADE_MASK_BYTES, UpgradeMask, Xfer, XferCrc, XferError,
    XferExt,
};

#[test]
fn composite_values_round_trip() {
    let bytes = save_with(|xfer| {
        let mut coord = Coord3D {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        xfer.xfer_coord3d(&mut coord).unwrap();
        xfer.xfer_object_id(&mut ObjectId(42)).unwrap();
        xfer.xfer_color(&mut 0x00FF_8000).unwrap();
        let mut ids = vec![ObjectId(1), ObjectId(2), ObjectId(3)];
        xfer.xfer_object_id_list(&mut ids).unwrap();
        let mut ints = vec![-1, 0, 9];
        xfer.xfer_int_list(&mut ints).unwrap();
        let mut matrix = Matrix3D::from_rows([
            [1.0, 2.0, 3.0, 4.0],
            [5.0, 6.0, 7.0, 8.0],
            [9.0, 10.0, 11.0, 12.0],
        ]);
        xfer.xfer_matrix3d(&mut matrix).unwrap();
    });

    let mut loader = load_from(&bytes);
    let mut coord = Coord3D::default();
    loader.xfer_coord3d(&mut coord).unwrap();
    assert_eq!(
        coord,
        Coord3D {
            x: 1.0,
            y: 2.0,
            z: 3.0
        }
    );

    let mut id = ObjectId::default();
    loader.xfer_object_id(&mut id).unwrap();
    assert_eq!(id, ObjectId(42));

    let mut color = 0;
    loader.xfer_color(&mut color).unwrap();
    assert_eq!(color, 0x00FF_8000);

    let mut ids = Vec::new();
    loader.xfer_object_id_list(&mut ids).unwrap();
    assert_eq!(ids, [ObjectId(1), ObjectId(2), ObjectId(3)]);

    let mut ints = Vec::new();
    loader.xfer_int_list(&mut ints).unwrap();
    assert_eq!(ints, [-1, 0, 9]);

    let mut matrix = Matrix3D::identity();
    loader.xfer_matrix3d(&mut matrix).unwrap();
    assert_eq!(matrix.row(0), Some([1.0, 2.0, 3.0, 4.0]));
    assert_eq!(matrix.row(1), Some([5.0, 6.0, 7.0, 8.0]));
    assert_eq!(matrix.row(2), Some([9.0, 10.0, 11.0, 12.0]));
}

#[test]
fn loading_into_a_populated_list_is_rejected() {
    let bytes = save_with(|xfer| {
        let mut ids = vec![ObjectId(1)];
        xfer.xfer_object_id_list(&mut ids).unwrap();
    });
    let mut loader = load_from(&bytes);
    let mut ids = vec![ObjectId(9)];
    assert_eq!(
        loader.xfer_object_id_list(&mut ids),
        Err(XferError::ListNotEmpty("object id list"))
    );
}

const UPGRADE_NAMES: [&str; 3] = ["UpgradeMain", "UpgradeSide", "UpgradeLate"];
const SCIENCE_NAMES: [&str; 2] = ["SCIENCE_ONE", "SCIENCE_TWO"];
const KIND_OF_NAMES: [&str; 2] = ["KINDOF_STRUCTURE", "KINDOF_INFANTRY"];

fn find(names: &[&str], name: &str) -> Option<i32> {
    names
        .iter()
        .position(|entry| *entry == name)
        .map(|index| i32::try_from(index).unwrap_or(0))
}

fn name_at<'a>(names: &'a [&'a str], index: i32) -> Option<&'a str> {
    usize::try_from(index)
        .ok()
        .and_then(|index| names.get(index).copied())
}

struct TestNames;

impl NameSource for TestNames {
    fn upgrade_count(&self) -> usize {
        UPGRADE_NAMES.len()
    }

    fn upgrade_name(&self, bit: i32) -> Option<&str> {
        name_at(&UPGRADE_NAMES, bit)
    }

    fn find_upgrade(&self, name: &str) -> Option<i32> {
        find(&UPGRADE_NAMES, name)
    }

    fn science_name(&self, science: i32) -> Option<&str> {
        name_at(&SCIENCE_NAMES, science)
    }

    fn find_science(&self, name: &str) -> Option<i32> {
        find(&SCIENCE_NAMES, name)
    }

    fn kind_of_name(&self, bit: i32) -> Option<&str> {
        name_at(&KIND_OF_NAMES, bit)
    }

    fn find_kind_of(&self, name: &str) -> Option<i32> {
        find(&KIND_OF_NAMES, name)
    }
}

#[test]
fn upgrade_masks_are_saved_by_name() {
    let mut mask = UpgradeMask::new();
    assert!(mask.set(0));
    assert!(mask.set(2));

    let bytes = save_with(|xfer| {
        xfer.xfer_upgrade_mask(&mut mask, &TestNames).unwrap();
    });
    // Version 1, a 16-bit name count, then two names.
    assert_eq!(bytes[0], 1);
    assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 2);
    assert_eq!(bytes[3], 11);
    assert_eq!(&bytes[4..15], b"UpgradeMain");
    assert_eq!(bytes[15], 11);
    assert_eq!(&bytes[16..27], b"UpgradeLate");

    let mut loader = load_from(&bytes);
    let mut restored = UpgradeMask::new();
    loader.xfer_upgrade_mask(&mut restored, &TestNames).unwrap();
    assert_eq!(restored, mask);

    let mut unknown = load_from(&[1, 1, 0, 3, b'B', b'a', b'd']);
    assert_eq!(
        unknown.xfer_upgrade_mask(&mut UpgradeMask::new(), &TestNames),
        Err(XferError::UnknownString("Bad".to_owned()))
    );
}

#[test]
fn upgrade_masks_are_crc_checked_as_raw_bytes() {
    let mut mask = UpgradeMask::new();
    assert!(mask.set(5));
    let mut crc = XferCrc::new();
    crc.open("test").unwrap();
    crc.xfer_upgrade_mask(&mut mask, &TestNames).unwrap();
    // The version marker is folded in first, then the four mask words.
    assert_eq!(crc.crc(), 0x110);
    assert_eq!(UPGRADE_MASK_BYTES, 16);
}

#[test]
fn sciences_and_kind_of_bits_round_trip_by_name() {
    let bytes = save_with(|xfer| {
        let mut science = 1;
        xfer.xfer_science_type(&mut science, &TestNames).unwrap();
        let mut sciences = vec![0, 1, 1];
        xfer.xfer_science_vec(&mut sciences, &TestNames).unwrap();
        let mut kind_of = 1;
        xfer.xfer_kind_of(&mut kind_of, &TestNames).unwrap();
    });

    let mut loader = load_from(&bytes);
    let mut science = 0;
    loader.xfer_science_type(&mut science, &TestNames).unwrap();
    assert_eq!(science, 1);
    let mut sciences = vec![7];
    loader.xfer_science_vec(&mut sciences, &TestNames).unwrap();
    assert_eq!(sciences, [0, 1, 1]);
    let mut kind_of = 0;
    loader.xfer_kind_of(&mut kind_of, &TestNames).unwrap();
    assert_eq!(kind_of, 1);

    // An unknown kind-of name leaves the previous value in place, matching `xferKindOf`.
    let mut unknown = load_from(&[1, 3, b'X', b'Y', b'Z']);
    let mut preserved = 5;
    unknown.xfer_kind_of(&mut preserved, &TestNames).unwrap();
    assert_eq!(preserved, 5);
}
