//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h` and
//! `Core/Libraries/Source/WWVegas/WWLib/chunkio.cpp`.
//! Westwood 3D (`.w3d`) binary chunk parser.
//!
//! The file format is an IFF-like hierarchy: each chunk has a little-endian
//! type and size. Upstream `ChunkLoadClass` (`Core/Libraries/Source/WWVegas/WWLib/chunkio.cpp` `Open_Chunk`)
//! navigates purely by the masked size (`Get_Size` in `chunkio.h`), so the
//! high size bit is *not* authoritative: some writers clear it on container
//! chunks (e.g. the mesh chunk in `Light.w3d`). The parser therefore recurses
//! into known container chunk types regardless of that bit, as well as into
//! any chunk whose bit is set.

#![warn(missing_docs)]

mod assets;
mod chunk_types;
mod error;

pub use assets::{
    W3dAabTree, W3dAabTreeNode, W3dAggregate, W3dAggregateClassInfo, W3dAggregateSubobject,
    W3dAlphaVector, W3dAlphaVectorKey, W3dAnimation, W3dAnimationChannel, W3dAsset, W3dBitChannel,
    W3dBox, W3dCollection, W3dCollectionPlacedObject, W3dCompressedAnimation,
    W3dCompressedBitChannel, W3dCompressedChannel, W3dDazzle, W3dEmitter, W3dEmitterBlurAnimation,
    W3dEmitterColorKey, W3dEmitterExtraInfo, W3dEmitterFrameAnimation, W3dEmitterInfo,
    W3dEmitterInfoV2, W3dEmitterLineProperties, W3dEmitterProperties, W3dEmitterRotation,
    W3dEmitterScalarKey, W3dEmitterUserData, W3dFxShader, W3dHModel, W3dHModelConnection,
    W3dHierarchy, W3dHlod, W3dHlodLevel, W3dHlodSubObject, W3dLod, W3dLodModel, W3dMaterialInfo,
    W3dMaterialPass, W3dMesh, W3dMorphAnimation, W3dMorphChannel, W3dMorphKey, W3dNullObject,
    W3dPivot, W3dRing, W3dShader, W3dSkinInfluence, W3dSphere, W3dTexture, W3dTextureParams,
    W3dTextureReplacer, W3dTextureStage, W3dTriangle, W3dVec2Key, W3dVectorKey, W3dVertex,
    W3dVertexMaterial, W3dVertexMaterialInfo, W3dVolumeRandomizer, decode_assets,
};
pub use chunk_types::W3dChunkType;
pub use error::W3dError;

/// Maximum accepted nesting depth for untrusted W3D data.
pub const MAX_CHUNK_DEPTH: usize = 64;

/// Maximum total chunks accepted in one W3D file.
pub const MAX_CHUNK_COUNT: usize = 1_048_576;

/// Bit in the size field indicating that the chunk contains child chunks.
pub const CONTAINER_CHUNK_BIT: u32 = 0x8000_0000;

/// Mask for the chunk payload size, excluding the eight-byte header.
pub const CHUNK_SIZE_MASK: u32 = 0x7fff_ffff;

/// Top-level W3D chunk header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W3dChunkHeader {
    /// Chunk type identifier.
    pub chunk_type: u32,
    /// Raw size field; the high bit indicates a container chunk.
    pub chunk_size: u32,
}

impl W3dChunkHeader {
    /// Returns whether this chunk contains nested chunks.
    #[must_use]
    pub const fn is_container(self) -> bool {
        self.chunk_size & CONTAINER_CHUNK_BIT != 0
    }

    /// Returns the payload size, excluding the eight-byte chunk header.
    #[must_use]
    pub const fn payload_size(self) -> usize {
        (self.chunk_size & CHUNK_SIZE_MASK) as usize
    }

    fn read(bytes: &[u8], offset: usize) -> Self {
        Self {
            chunk_type: u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()),
            chunk_size: u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()),
        }
    }
}

/// A parsed W3D chunk.
///
/// Container chunks populate `children`; leaf chunks preserve their raw
/// payload in `data`. Unknown chunk types are retained without interpretation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dChunk {
    /// Parsed chunk header.
    pub header: W3dChunkHeader,
    /// Child chunks, empty for leaf chunks.
    pub children: Vec<Self>,
    /// Raw payload bytes, empty for container chunks.
    pub data: Vec<u8>,
}

/// Parses a W3D file and decodes each top-level render asset.
///
/// # Errors
///
/// Returns a parsing error for malformed chunks or a typed-decoding error
/// when a recognized render-object chunk is structurally invalid.
pub fn parse_assets(bytes: &[u8]) -> Result<Vec<W3dAsset>, W3dError> {
    let chunks = parse_chunks(bytes)?;
    decode_assets(&chunks)
}

/// Parses all chunks in a W3D file or nested chunk payload.
///
/// The parser validates every boundary before slicing or allocating. Unknown
/// chunk identifiers remain available to callers as raw leaf data.
///
/// # Errors
///
/// Returns an error for truncated headers, payloads extending beyond their
/// containing region, or nesting deeper than [`MAX_CHUNK_DEPTH`].
pub fn parse_chunks(bytes: &[u8]) -> Result<Vec<W3dChunk>, W3dError> {
    let mut total_chunks = 0;
    parse_region(bytes, 0, &mut total_chunks)
}

fn parse_region(
    bytes: &[u8],
    depth: usize,
    total_chunks: &mut usize,
) -> Result<Vec<W3dChunk>, W3dError> {
    if depth > MAX_CHUNK_DEPTH {
        return Err(W3dError::NestingTooDeep);
    }

    let mut chunks = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        *total_chunks = (*total_chunks)
            .checked_add(1)
            .ok_or(W3dError::TooManyChunks)?;
        if *total_chunks > MAX_CHUNK_COUNT {
            return Err(W3dError::TooManyChunks);
        }
        let remaining = bytes.len() - offset;
        if remaining < 8 {
            return Err(W3dError::TruncatedHeader { offset });
        }

        let header = W3dChunkHeader::read(bytes, offset);
        let payload_start = offset + 8;
        let payload_size = header.payload_size();
        let available = bytes.len() - payload_start;
        if payload_size > available {
            return Err(W3dError::ChunkOutOfBounds {
                offset,
                declared: payload_size,
                remaining: available,
            });
        }

        let payload_end = payload_start + payload_size;
        let payload = &bytes[payload_start..payload_end];
        // Upstream navigates by masked size only (chunkio.cpp Open_Chunk);
        // the container bit is set by most writers but cleared by some on
        // genuine wrappers, so known container types always recurse.
        let (children, data) =
            if header.is_container() || chunk_types::is_known_container_type(header.chunk_type) {
                (parse_region(payload, depth + 1, total_chunks)?, Vec::new())
            } else {
                (Vec::new(), payload.to_vec())
            };

        chunks.push(W3dChunk {
            header,
            children,
            data,
        });
        offset = payload_end;
    }

    Ok(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(chunk_type: u32, payload: &[u8], container: bool) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(8 + payload.len());
        bytes.extend_from_slice(&chunk_type.to_le_bytes());
        let payload_size = u32::try_from(payload.len()).expect("test payload fits in u32");
        let size = payload_size | if container { CONTAINER_CHUNK_BIT } else { 0 };
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    #[test]
    fn parses_leaf_chunk_and_preserves_unknown_payload() {
        let bytes = chunk(0xfeed_beef, &[1, 2, 3, 4], false);
        let parsed = parse_chunks(&bytes).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].header.chunk_type, 0xfeed_beef);
        assert!(!parsed[0].header.is_container());
        assert_eq!(parsed[0].data, [1, 2, 3, 4]);
    }

    #[test]
    fn parses_nested_container_chunks() {
        let leaf = chunk(W3dChunkType::Vertices as u32, &[9, 8, 7], false);
        let parent = chunk(W3dChunkType::Mesh as u32, &leaf, true);
        let parsed = parse_chunks(&parent).unwrap();
        assert_eq!(parsed.len(), 1);
        assert!(parsed[0].header.is_container());
        assert_eq!(parsed[0].children.len(), 1);
        assert_eq!(parsed[0].children[0].data, [9, 8, 7]);
    }

    #[test]
    fn parses_container_with_clear_container_bit_by_known_type() {
        // Regression repro shape: Light.w3d's mesh chunk (type 0) has the
        // container bit CLEAR yet contains valid subchunks. Upstream
        // ChunkLoadClass navigates by masked size, not by the bit.
        let header_payload = vec![0_u8; 116];
        let leaf = chunk(W3dChunkType::MeshHeader3 as u32, &header_payload, false);
        let parent = chunk(W3dChunkType::Mesh as u32, &leaf, false);
        assert_eq!(parent[4], 124); // size field low byte, bit clear
        let parsed = parse_chunks(&parent).unwrap();
        assert_eq!(parsed.len(), 1);
        assert!(!parsed[0].header.is_container());
        assert_eq!(parsed[0].children.len(), 1);
        assert_eq!(parsed[0].children[0].header.chunk_type, 0x1f);
        assert_eq!(parsed[0].data.len(), 0);
        let assets = parse_assets(&parent).unwrap();
        assert!(matches!(assets[0], W3dAsset::Mesh(_)));
    }

    #[test]
    fn aggregate_header_chunk_is_leaf_not_container() {
        // W3D_CHUNK_AGGREGATE_HEADER (0x601) is a 20-byte leaf (agg_def.cpp
        // Read_Header); its payload must not be recursed into.
        let mut header_payload = vec![0_u8; 20];
        header_payload[0..4].copy_from_slice(&0x0001_0003_u32.to_le_bytes());
        header_payload[4..7].copy_from_slice(b"Agg");
        let leaf = chunk(0x601, &header_payload, false);
        let parent = chunk(0x600, &leaf, false);
        let parsed = parse_chunks(&parent).unwrap();
        assert_eq!(parsed[0].children.len(), 1);
        assert_eq!(parsed[0].children[0].data, header_payload);
        assert_eq!(parsed[0].children[0].children.len(), 0);
    }

    #[test]
    fn unknown_leaf_with_clear_bit_stays_leaf_even_if_payload_looks_chunky() {
        let inner = chunk(0x2, &[1, 2, 3], false);
        let bytes = chunk(0xfeed_beef, &inner, false);
        let parsed = parse_chunks(&bytes).unwrap();
        assert_eq!(parsed[0].data, inner);
        assert_eq!(parsed[0].children.len(), 0);
    }

    /// Local-file repro: needs a checkout with the upstream submodule.
    /// Set `W3D_LIGHT_FILE` to override the default bundled-sample path.
    #[test]
    #[ignore = "requires the upstream Light.w3d sample on disk"]
    fn bundled_light_w3d_decodes_mesh_despite_clear_container_bit() {
        let path = std::env::var_os("W3D_LIGHT_FILE").map_or_else(
            || {
                std::path::PathBuf::from(
                    "external/generals-game-code/Core/Tools/W3DView/Res/Light.w3d",
                )
            },
            std::path::PathBuf::from,
        );
        let bytes = std::fs::read(&path).expect("Light.w3d sample readable");
        let assets = parse_assets(&bytes).unwrap();
        assert!(
            matches!(assets.first(), Some(W3dAsset::Mesh(mesh)) if !mesh.chunks.is_empty()),
            "first asset should be the bit-clear mesh: {assets:?}",
        );
    }

    #[test]
    fn rejects_truncated_header() {
        assert_eq!(
            parse_chunks(&[1, 2, 3, 4]),
            Err(W3dError::TruncatedHeader { offset: 0 })
        );
    }

    #[test]
    fn rejects_payload_beyond_parent_boundary() {
        let bytes = [1, 0, 0, 0, 5, 0, 0, 0, 0xaa];
        assert_eq!(
            parse_chunks(&bytes),
            Err(W3dError::ChunkOutOfBounds {
                offset: 0,
                declared: 5,
                remaining: 1,
            })
        );
    }

    #[test]
    fn rejects_malformed_nested_container() {
        let child = [1, 0, 0, 0, 5, 0, 0, 0, 0xaa];
        let bytes = chunk(0, &child, true);
        assert!(matches!(
            parse_chunks(&bytes),
            Err(W3dError::ChunkOutOfBounds { .. })
        ));
    }

    #[test]
    fn typed_decoder_preserves_unknown_root_leaf_data() {
        let bytes = chunk(0xfeed_beef, &[9, 8, 7, 6], false);
        let assets = parse_assets(&bytes).unwrap();
        assert!(matches!(
            &assets[0],
            W3dAsset::Other {
                chunk_type: 0xfeed_beef,
                chunk_size: 4,
                data,
                ..
            } if data == &[9, 8, 7, 6]
        ));
    }

    #[test]
    fn rejects_chunk_count_over_limit_before_allocating_another_node() {
        let bytes = chunk(0xfeed, &[], false);
        let mut count = MAX_CHUNK_COUNT;
        assert_eq!(
            parse_region(&bytes, 0, &mut count),
            Err(W3dError::TooManyChunks)
        );
    }

    #[test]
    fn rejects_nesting_beyond_the_parser_limit() {
        let mut bytes = chunk(0xfeed, &[], false);
        for _ in 0..=MAX_CHUNK_DEPTH {
            bytes = chunk(0xfeed, &bytes, true);
        }
        assert_eq!(parse_chunks(&bytes), Err(W3dError::NestingTooDeep));
    }
}
