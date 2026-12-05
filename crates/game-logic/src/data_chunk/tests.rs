//! Data-chunk round-trip, parser-dispatch, and malformed-input tests.

use std::cell::RefCell;
use std::rc::Rc;

use sage_core::{AsciiString, NameKeyGenerator, UnicodeString};

use super::{DataChunkError, DataChunkInput, DataChunkOutput, DataChunkReader};
use crate::Dict;

fn names() -> NameKeyGenerator {
    let mut names = NameKeyGenerator::new();
    names.init();
    names
}

fn first_chunk_offset(bytes: &[u8]) -> usize {
    let count = i32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let mut position = 8;
    for _ in 0..count {
        let length = usize::from(bytes[position]);
        position += 1 + length + 4;
    }
    position
}

#[test]
fn round_trips_primitives_and_nested_chunks() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Root", 3).unwrap();
    output.write_int(-42);
    output.write_real(1.5);
    output.write_byte(7);
    output
        .write_ascii_string(&AsciiString::from("hello"))
        .unwrap();
    output
        .write_unicode_string(&UnicodeString::from("café"))
        .unwrap();
    output.write_array_of_bytes(&[1, 2, 3]);
    output.open_data_chunk("Child", 9).unwrap();
    output.write_int(99);
    output.close_data_chunk().unwrap();
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    assert!(reader.is_valid_file_type());
    let info = reader.open_data_chunk().unwrap();
    assert_eq!(info.label, "Root");
    assert_eq!(info.parent_label, "");
    assert_eq!(info.version, 3);
    assert_eq!(reader.chunk_label(), Some("Root"));
    assert_eq!(reader.chunk_data_size(), Some(info.data_size));

    assert_eq!(reader.read_int().unwrap(), -42);
    assert_eq!(reader.read_real().unwrap(), 1.5);
    assert_eq!(reader.read_byte().unwrap(), 7);
    assert_eq!(reader.read_ascii_string().unwrap().to_string(), "hello");
    assert_eq!(reader.read_unicode_string().unwrap().to_string(), "café");
    assert_eq!(reader.read_array_of_bytes(3).unwrap(), [1, 2, 3]);

    let child = reader.open_data_chunk().unwrap();
    assert_eq!(child.label, "Child");
    assert_eq!(child.parent_label, "Root");
    assert_eq!(child.version, 9);
    assert_eq!(reader.read_int().unwrap(), 99);
    assert!(reader.at_end_of_chunk());
    reader.close_data_chunk().unwrap();
    reader.close_data_chunk().unwrap();
    assert!(reader.at_end_of_file());
}

#[test]
fn parser_dispatch_respects_label_and_parent_scope() {
    #[derive(Debug, Default)]
    struct Captured {
        root_int: i32,
        root_text: String,
        child_int: i32,
        child_parent: String,
        child_version: u16,
        decoy_called: bool,
    }

    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Root", 2).unwrap();
    output.write_int(17);
    output
        .write_ascii_string(&AsciiString::from("root"))
        .unwrap();
    output.open_data_chunk("Child", 5).unwrap();
    output.write_int(23);
    output.close_data_chunk().unwrap();
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();

    let state = Rc::new(RefCell::new(Captured::default()));
    let decoy_state = Rc::clone(&state);
    let mut input = DataChunkInput::from_bytes(&bytes).unwrap();
    input.register_parser("Root", "Root", move |_, _| {
        decoy_state.borrow_mut().decoy_called = true;
        Ok(true)
    });

    let root_state = Rc::clone(&state);
    input.register_parser("Root", "", move |file, info| {
        {
            let mut captured = root_state.borrow_mut();
            captured.root_int = file.read_int()?;
            captured.root_text = file.read_ascii_string()?.to_string();
        }
        let child_state = Rc::clone(&root_state);
        file.register_parser("Child", info.label.clone(), move |file, info| {
            let mut captured = child_state.borrow_mut();
            captured.child_int = file.read_int()?;
            captured.child_parent = info.parent_label.clone();
            captured.child_version = info.version;
            Ok(true)
        });
        file.parse()?;
        Ok(true)
    });

    assert!(input.parse().unwrap());
    let captured = state.borrow();
    assert_eq!(captured.root_int, 17);
    assert_eq!(captured.root_text, "root");
    assert_eq!(captured.child_int, 23);
    assert_eq!(captured.child_parent, "Root");
    assert_eq!(captured.child_version, 5);
    assert!(!captured.decoy_called);
}

#[test]
fn dict_and_name_keys_round_trip() {
    let mut names = names();
    let key_bool = names.name_to_key("BoolKey");
    let key_int = names.name_to_key("IntKey");
    let key_real = names.name_to_key("RealKey");
    let key_ascii = names.name_to_key("AsciiKey");
    let key_unicode = names.name_to_key("UnicodeKey");
    let key_name = names.name_to_key("TemplateName");

    let mut dict = Dict::new();
    dict.set_bool(key_bool, true).unwrap();
    dict.set_int(key_int, -7).unwrap();
    dict.set_real(key_real, 2.25).unwrap();
    dict.set_ascii_string(key_ascii, AsciiString::from("alpha"))
        .unwrap();
    dict.set_unicode_string(key_unicode, UnicodeString::from("beta"))
        .unwrap();

    let mut output = DataChunkOutput::new();
    output.open_data_chunk("DictChunk", 1).unwrap();
    output.write_dict(&dict, &names).unwrap();
    output.write_name_key(key_name, &names).unwrap();
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    reader.open_data_chunk().unwrap();
    let decoded = reader.read_dict(&mut names).unwrap();
    let decoded_name = reader.read_name_key(&mut names).unwrap();
    reader.close_data_chunk().unwrap();

    assert_eq!(decoded.pair_count(), 5);
    assert!(decoded.get_bool(key_bool));
    assert_eq!(decoded.get_int(key_int), -7);
    assert_eq!(decoded.get_real(key_real), 2.25);
    assert_eq!(decoded.get_ascii_string(key_ascii).to_string(), "alpha");
    assert_eq!(decoded.get_unicode_string(key_unicode).to_string(), "beta");
    assert_eq!(decoded_name, key_name);
}

#[test]
fn close_skips_unread_payload_and_keeps_later_chunks_aligned() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Skipped", 1).unwrap();
    output.write_int(1);
    output.write_int(2);
    output.write_int(3);
    output.close_data_chunk().unwrap();
    output.open_data_chunk("Next", 1).unwrap();
    output.write_int(4);
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    reader.open_data_chunk().unwrap();
    assert_eq!(reader.read_int().unwrap(), 1);
    reader.close_data_chunk().unwrap();
    let next = reader.open_data_chunk().unwrap();
    assert_eq!(next.label, "Next");
    assert_eq!(reader.read_int().unwrap(), 4);
}

#[test]
fn reset_rewinds_to_the_first_chunk() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Root", 1).unwrap();
    output.write_int(5);
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    reader.open_data_chunk().unwrap();
    assert_eq!(reader.read_int().unwrap(), 5);
    reader.close_data_chunk().unwrap();
    reader.reset();
    assert_eq!(reader.open_data_chunk().unwrap().label, "Root");
    assert_eq!(reader.read_int().unwrap(), 5);
}

#[test]
fn reads_past_the_chunk_payload_are_rejected() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Tiny", 1).unwrap();
    output.write_int(5);
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    reader.open_data_chunk().unwrap();
    assert_eq!(reader.read_int().unwrap(), 5);
    assert_eq!(reader.read_int(), Err(DataChunkError::ChunkOverrun));
    assert!(reader.at_end_of_chunk());
}

#[test]
fn reads_outside_a_chunk_are_rejected() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Root", 1).unwrap();
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();
    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    assert_eq!(reader.read_int(), Err(DataChunkError::NoOpenChunk));
}

#[test]
fn truncated_payload_is_rejected_when_opening() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Root", 1).unwrap();
    output.write_int(5);
    output.close_data_chunk().unwrap();
    let mut bytes = output.finish().unwrap();
    bytes.pop();

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    assert!(matches!(
        reader.open_data_chunk(),
        Err(DataChunkError::UnexpectedEof { .. })
    ));
}

#[test]
fn unknown_chunk_id_is_rejected() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Root", 1).unwrap();
    output.write_int(5);
    output.close_data_chunk().unwrap();
    let mut bytes = output.finish().unwrap();
    let offset = first_chunk_offset(&bytes);
    bytes[offset..offset + 4].copy_from_slice(&999_u32.to_le_bytes());

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    assert_eq!(
        reader.open_data_chunk(),
        Err(DataChunkError::UnknownChunkId(999))
    );
}

#[test]
fn invalid_dict_type_byte_is_rejected() {
    let mut names = names();
    let key = names.name_to_key("Key");
    let mut dict = Dict::new();
    dict.set_int(key, 1).unwrap();

    let mut output = DataChunkOutput::new();
    output.open_data_chunk("DictChunk", 1).unwrap();
    output.write_dict(&dict, &names).unwrap();
    output.close_data_chunk().unwrap();
    let mut bytes = output.finish().unwrap();

    let payload = first_chunk_offset(&bytes) + 10;
    bytes[payload + 2] = 0x7f; // packed type byte of the first pair

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    reader.open_data_chunk().unwrap();
    assert_eq!(
        reader.read_dict(&mut names),
        Err(DataChunkError::InvalidDictType(0x7f))
    );
}

#[test]
fn output_rejects_unbalanced_chunks() {
    let mut output = DataChunkOutput::new();
    assert_eq!(
        output.close_data_chunk(),
        Err(DataChunkError::ChunkStackUnderflow)
    );
    output.open_data_chunk("Root", 1).unwrap();
    assert_eq!(output.finish(), Err(DataChunkError::UnclosedChunk));
}

#[test]
fn oversized_symbol_names_are_rejected() {
    let name = "x".repeat(usize::from(u8::MAX) + 1);
    let mut output = DataChunkOutput::new();
    assert!(matches!(
        output.open_data_chunk(&name, 1),
        Err(DataChunkError::LengthTooLong { .. })
    ));
}

#[test]
fn non_chunk_stream_reports_invalid_type() {
    let mut input = DataChunkInput::from_bytes(b"not a chunk stream").unwrap();
    assert!(!input.is_valid_file_type());
    assert!(!input.parse().unwrap());
}

#[test]
fn chunk_header_version_and_size_are_preserved() {
    let mut output = DataChunkOutput::new();
    output.open_data_chunk("Root", 0x1234).unwrap();
    output.write_byte(1);
    output.write_byte(2);
    output.close_data_chunk().unwrap();
    let bytes = output.finish().unwrap();

    let mut reader = DataChunkReader::from_bytes(&bytes).unwrap();
    let info = reader.open_data_chunk().unwrap();
    assert_eq!(info.version, 0x1234);
    assert_eq!(info.data_size, 2);
    assert_eq!(reader.chunk_version(), Some(0x1234));
    assert_eq!(reader.chunk_data_size_left(), Some(2));
}
