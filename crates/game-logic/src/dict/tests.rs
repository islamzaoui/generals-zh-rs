
use super::{DICT_MAX_LEN, Dict, DictDataType, DictError, DictValue};
use sage_core::{AsciiString, NameKey, UnicodeString};

fn key(value: u32) -> NameKey {
    NameKey(value)
}

#[test]
fn pairs_iterate_in_name_key_order() {
    let mut dict = Dict::new();
    dict.set_int(key(30), 3).unwrap();
    dict.set_int(key(10), 1).unwrap();
    dict.set_int(key(20), 2).unwrap();

    let keys: Vec<_> = dict.iter().map(|(key, _)| key.0).collect();
    assert_eq!(keys, [10, 20, 30]);
    assert_eq!(dict.nth_key(0), key(10));
    assert_eq!(dict.nth_int(1), 2);
    assert_eq!(dict.nth_key(3), NameKey::INVALID);
    assert_eq!(dict.nth_type(3), DictDataType::None);
}

#[test]
fn setting_a_new_type_replaces_the_old_value() {
    let mut dict = Dict::new();
    dict.set_int(key(1), 7).unwrap();
    assert_eq!(dict.get_type(key(1)), DictDataType::Int);
    dict.set_ascii_string(key(1), AsciiString::from("Alpha"))
        .unwrap();
    assert_eq!(dict.get_type(key(1)), DictDataType::AsciiString);
    assert_eq!(dict.get_int(key(1)), 0);
    assert_eq!(dict.get_ascii_string(key(1)).to_string(), "Alpha");
    assert_eq!(dict.pair_count(), 1);
}

#[test]
fn missing_and_mistyped_lookups_return_defaults() {
    let mut dict = Dict::new();
    dict.set_bool(key(1), true).unwrap();
    dict.set_real(key(2), 1.5).unwrap();
    dict.set_unicode_string(key(3), UnicodeString::from("Café"))
        .unwrap();

    assert!(dict.get_bool(key(1)));
    assert_eq!(dict.get_int(key(1)), 0);
    assert_eq!(dict.get_real(key(2)), 1.5);
    assert!(!dict.get_bool(key(99)));
    assert_eq!(dict.get_ascii_string(key(99)).to_string(), "");
    assert_eq!(dict.get_unicode_string(key(3)).to_string(), "Café");
    assert!(dict.try_get_bool(key(2)).is_none());
    assert!(dict.known(key(1), DictDataType::Bool));
    assert!(!dict.known(key(1), DictDataType::Int));
}

#[test]
fn copy_pair_from_replaces_or_removes() {
    let mut source = Dict::new();
    source.set_int(key(1), 11).unwrap();
    source
        .set_ascii_string(key(2), AsciiString::from("Two"))
        .unwrap();

    let mut target = Dict::new();
    target.set_real(key(1), 0.5).unwrap();
    target.set_int(key(2), 2).unwrap();
    target.set_int(key(3), 3).unwrap();

    target.copy_pair_from(&source, key(1)).unwrap();
    target.copy_pair_from(&source, key(2)).unwrap();
    target.copy_pair_from(&source, key(3)).unwrap();

    assert_eq!(target.get_type(key(1)), DictDataType::Int);
    assert_eq!(target.get_int(key(1)), 11);
    assert_eq!(target.get_ascii_string(key(2)).to_string(), "Two");
    assert!(!target.remove(key(3)));
    assert!(target.remove(key(2)));
    assert_eq!(target.pair_count(), 1);
}

#[test]
fn invalid_keys_and_capacity_are_rejected() {
    let mut dict = Dict::new();
    assert_eq!(
        dict.set_int(NameKey::INVALID, 1),
        Err(DictError::InvalidKey)
    );
    assert!(dict.is_empty());

    for value in 1..=u32::try_from(DICT_MAX_LEN).unwrap() {
        dict.set_int(key(value), i32::try_from(value).unwrap())
            .unwrap();
    }
    assert_eq!(dict.pair_count(), DICT_MAX_LEN);
    let overflow_key = key(u32::try_from(DICT_MAX_LEN).unwrap() + 1);
    assert_eq!(dict.set_bool(overflow_key, true), Err(DictError::Full));
    assert_eq!(dict.set_int(key(1), 9).unwrap(), ());
    assert_eq!(dict.get_int(key(1)), 9);
}

#[test]
fn values_report_their_declared_type() {
    assert_eq!(
        DictValue::AsciiString(AsciiString::from("x")).data_type(),
        DictDataType::AsciiString
    );
    assert_eq!(DictValue::Real(1.0).data_type(), DictDataType::Real);
}
