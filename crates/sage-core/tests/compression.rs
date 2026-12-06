//! Decodes streams produced by the pinned upstream EAC encoders
//! (`Core/Libraries/Source/Compression/EAC/*encode.cpp`), compiled with MSVC
//! and wrapped in the `CompressionManager` container header. Inputs are the
//! matching raw files in `tests/fixtures/compression/`.

use std::fs;
use std::path::PathBuf;

use sage_core::compression::{
    CompressionError, CompressionType, compression_type, decompress_data, is_data_compressed,
    uncompressed_size,
};

fn fixture(name: &str) -> Vec<u8> {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "tests",
        "fixtures",
        "compression",
        name,
    ]
    .iter()
    .collect();
    fs::read(&path).unwrap_or_else(|err| panic!("reading {}: {err}", path.display()))
}

const INPUTS: [&str; 6] = ["text", "random", "runs", "code", "one", "short"];

fn input_for(name: &str) -> Vec<u8> {
    let file = match name {
        "text" => "text.txt",
        "code" => "code.bin",
        "random" => "random.bin",
        "runs" => "runs.bin",
        "one" => "one.bin",
        "short" => "short.bin",
        other => panic!("unknown input {other}"),
    };
    fixture(file)
}

#[test]
fn decodes_refpack_streams_from_upstream_encoder() {
    for name in INPUTS {
        let packed = fixture(&format!("out_ear_{name}.bin"));
        assert_eq!(
            compression_type(&packed),
            CompressionType::RefPack,
            "{name}"
        );
        assert_eq!(
            decompress_data(&packed).expect(name),
            input_for(name),
            "{name}"
        );
    }
}

#[test]
fn decodes_btree_streams_from_upstream_encoder() {
    for name in INPUTS {
        let packed = fixture(&format!("out_eab_{name}.bin"));
        assert_eq!(compression_type(&packed), CompressionType::BTree, "{name}");
        assert_eq!(
            decompress_data(&packed).expect(name),
            input_for(name),
            "{name}"
        );
    }
}

#[test]
fn decodes_huffman_streams_from_upstream_encoder() {
    for name in INPUTS {
        let packed = fixture(&format!("out_eah_{name}.bin"));
        assert_eq!(compression_type(&packed), CompressionType::Huff, "{name}");
        assert_eq!(
            decompress_data(&packed).expect(name),
            input_for(name),
            "{name}"
        );
    }
}

#[test]
fn reports_uncompressed_size_from_container_header() {
    for name in INPUTS {
        let packed = fixture(&format!("out_eah_{name}.bin"));
        assert_eq!(uncompressed_size(&packed), input_for(name).len(), "{name}");
        assert!(is_data_compressed(&packed));
    }
}

#[test]
fn raw_data_is_not_treated_as_compressed() {
    let raw = input_for("text");
    assert!(!is_data_compressed(&raw));
    assert_eq!(uncompressed_size(&raw), raw.len());
    assert_eq!(decompress_data(&raw), Err(CompressionError::Unsupported));
    assert_eq!(compression_type(b"EAR"), CompressionType::None);
}

#[test]
fn zlib_container_round_trips() {
    use std::io::Write;
    let input = input_for("text");
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    encoder.write_all(&input).unwrap();
    let stream = encoder.finish().unwrap();
    let mut packed = b"ZL6\0".to_vec();
    let size = i32::try_from(input.len()).expect("fixture fits in i32");
    packed.extend_from_slice(&size.to_le_bytes());
    packed.extend_from_slice(&stream);
    assert_eq!(compression_type(&packed), CompressionType::Zlib6);
    assert_eq!(decompress_data(&packed).unwrap(), input);
}

#[test]
fn declared_size_must_match_decoded_size() {
    let mut packed = fixture("out_ear_text.bin");
    let declared = i32::from_le_bytes([packed[4], packed[5], packed[6], packed[7]]);
    packed[4..8].copy_from_slice(&(declared + 1).to_le_bytes());
    assert!(decompress_data(&packed).is_err());
}

#[test]
fn truncated_streams_are_rejected_without_panicking() {
    for codec in ["ear", "eab", "eah"] {
        let packed = fixture(&format!("out_{codec}_text.bin"));
        for cut in 0..packed.len() {
            let result = decompress_data(&packed[..cut]);
            assert!(result.is_err(), "{codec} cut at {cut} decoded");
        }
    }
}

#[test]
fn corrupted_streams_never_panic() {
    for codec in ["ear", "eab", "eah"] {
        for name in ["text", "runs", "code"] {
            let packed = fixture(&format!("out_{codec}_{name}.bin"));
            for index in (8..packed.len()).step_by(7) {
                for flip in [0x01u8, 0x80, 0xff] {
                    let mut damaged = packed.clone();
                    damaged[index] ^= flip;
                    // Either a clean error or some bytes; the requirement is no panic.
                    let _ = decompress_data(&damaged);
                }
            }
        }
    }
}

#[test]
fn decodes_nox_streams_from_upstream_lzhl() {
    // "one" is omitted: upstream `CompressMemory` refuses inputs under 4 bytes, so no
    // NOX container exists for it (`DecompressMemory` rejects bodies under 4 bytes too).
    for name in ["text", "code", "runs", "random", "short"] {
        let packed = fixture(&format!("nox_{name}.bin"));
        assert_eq!(compression_type(&packed), CompressionType::NoxLzh, "{name}");
        assert_eq!(
            decompress_data(&packed).expect(name),
            input_for(name),
            "{name}"
        );
    }
}

#[test]
fn decodes_multi_block_nox_stream() {
    // Upstream compresses in 500000-byte LZHL blocks, so this stream spans two blocks.
    // The input is 500000 zero bytes followed by "NOXBLOCK%05d" records 1..=1500.
    let mut input = vec![0u8; 500_000];
    for index in 1..=1500 {
        input.extend_from_slice(format!("NOXBLOCK{index:05}").as_bytes());
    }
    let packed = fixture("nox_multi.bin");
    assert_eq!(decompress_data(&packed).expect("multi-block"), input);
}
