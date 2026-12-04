//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h and Core/Libraries/Source/WWVegas/WWLib/chunkio.cpp.
//! Westwood 3D (`.w3d`) binary chunk parser.
//!
//! The file format is an IFF-like hierarchy: each chunk has a little-endian
//! type and size, and the high bit of the size marks a container chunk.

#![warn(missing_docs)]

mod assets;

pub use assets::{
    W3dAabTree, W3dAabTreeNode, W3dAnimation, W3dAnimationChannel, W3dAsset, W3dBitChannel, W3dBox,
    W3dCompressedAnimation, W3dCompressedBitChannel, W3dCompressedChannel, W3dEmitter,
    W3dEmitterBlurAnimation, W3dEmitterColorKey, W3dEmitterExtraInfo, W3dEmitterFrameAnimation,
    W3dEmitterInfo, W3dEmitterInfoV2, W3dEmitterLineProperties, W3dEmitterProperties,
    W3dEmitterRotation, W3dEmitterScalarKey, W3dEmitterUserData, W3dFxShader, W3dHierarchy,
    W3dHlod, W3dHlodLevel, W3dHlodSubObject, W3dMaterialInfo, W3dMaterialPass, W3dMesh, W3dPivot,
    W3dShader, W3dSkinInfluence, W3dTexture, W3dTextureStage, W3dTriangle, W3dVertex,
    W3dVertexMaterial, W3dVertexMaterialInfo, W3dVolumeRandomizer, decode_assets,
};

/// Maximum accepted nesting depth for untrusted W3D data.
pub const MAX_CHUNK_DEPTH: usize = 64;

/// Maximum total chunks accepted in one W3D file.
pub const MAX_CHUNK_COUNT: usize = 1_048_576;

/// Bit in the size field indicating that the chunk contains child chunks.
pub const CONTAINER_CHUNK_BIT: u32 = 0x8000_0000;

/// Mask for the chunk payload size, excluding the eight-byte header.
pub const CHUNK_SIZE_MASK: u32 = 0x7fff_ffff;

/// W3D chunk identifiers used by Generals and Zero Hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum W3dChunkType {
    /// Mesh root chunk.
    Mesh = 0x000,
    /// Mesh vertex array.
    Vertices = 0x002,
    /// Mesh vertex-normal array.
    VertexNormals = 0x003,
    /// Mesh user text string.
    MeshUserText = 0x00c,
    /// Per-vertex shade index array.
    VertexShadeIndices = 0x022,
    /// Mesh vertex influences.
    VertexInfluences = 0x00e,
    /// Version 3 mesh header.
    MeshHeader3 = 0x01f,
    /// Mesh triangle array.
    Triangles = 0x020,
    /// Mesh vertex tangent array.
    VertexTangents = 0x060,
    /// Mesh vertex binormal array.
    VertexBinormals = 0x061,
    /// Axis-aligned bounding-box tree wrapper.
    AabTree = 0x090,
    /// Axis-aligned bounding-box tree header.
    AabTreeHeader = 0x091,
    /// AAB tree polygon index array.
    AabTreePolygonIndices = 0x092,
    /// AAB tree node array.
    AabTreeNodes = 0x093,
    /// Mesh material pass-count metadata.
    MaterialInfo = 0x028,
    /// Mesh shader table.
    Shaders = 0x029,
    /// FX shader table.
    FxShaders = 0x050,
    /// FX shader record wrapper.
    FxShader = 0x051,
    /// FX shader technique/name info.
    FxShaderInfo = 0x052,
    /// FX shader constant value block.
    FxShaderConstant = 0x053,
    /// Mesh vertex-material table.
    VertexMaterials = 0x02a,
    /// Mesh vertex-material record wrapper.
    VertexMaterial = 0x02b,
    /// Vertex-material name.
    VertexMaterialName = 0x02c,
    /// Fixed-function vertex-material properties.
    VertexMaterialInfo = 0x02d,
    /// First-stage texture mapper arguments.
    VertexMapperArgs0 = 0x02e,
    /// Second-stage texture mapper arguments.
    VertexMapperArgs1 = 0x02f,
    /// Mesh texture table.
    Textures = 0x030,
    /// Mesh texture record wrapper.
    Texture = 0x031,
    /// Texture filename.
    TextureName = 0x032,
    /// Texture animation metadata.
    TextureInfo = 0x033,
    /// Mesh material pass.
    MaterialPass = 0x038,
    /// Per-vertex-material indices.
    VertexMaterialIds = 0x039,
    /// Per-triangle shader IDs.
    ShaderIds = 0x03a,
    /// Per-pass diffuse color array.
    DiffuseColor = 0x03b,
    /// Per-vertex diffuse illumination.
    DiffuseIllumination = 0x03c,
    /// Per-vertex specular color.
    SpecularColor = 0x03e,
    /// Per-triangle FX shader IDs.
    FxShaderIds = 0x03f,
    /// Texture stage wrapper.
    TextureStage = 0x048,
    /// Per-vertex stage texture coordinates.
    StageTexcoords = 0x04a,
    /// Per-face texture-coordinate indices.
    PerFaceTexcoordIds = 0x04b,
    /// Per-face or pass-wide texture indices.
    TextureIds = 0x049,
    /// Hierarchy root chunk.
    Hierarchy = 0x100,
    /// Hierarchy header.
    HierarchyHeader = 0x101,
    /// Hierarchy pivots.
    Pivots = 0x102,
    /// Optional per-pivot exporter fixup matrices.
    PivotFixups = 0x103,
    /// Animation root chunk.
    Animation = 0x200,
    /// Animation header.
    AnimationHeader = 0x201,
    /// Animation channel.
    AnimationChannel = 0x202,
    /// Animation visibility/boolean channel.
    BitChannel = 0x203,
    /// Compressed animation root chunk.
    CompressedAnimation = 0x280,
    /// Compressed animation header.
    CompressedAnimationHeader = 0x281,
    /// Compressed animation channel.
    CompressedAnimationChannel = 0x282,
    /// Compressed animation visibility/boolean channel.
    CompressedBitChannel = 0x283,
    /// Particle emitter root chunk.
    Emitter = 0x500,
    /// Particle emitter header.
    EmitterHeader = 0x501,
    /// Application-defined emitter user data.
    EmitterUserData = 0x502,
    /// Base particle parameters.
    EmitterInfo = 0x503,
    /// Extended version-two particle parameters.
    EmitterInfoV2 = 0x504,
    /// Animated emitter properties.
    EmitterProperties = 0x505,
    /// Obsolete standalone emitter color key.
    ObsoleteEmitterColorKey = 0x506,
    /// Obsolete standalone emitter opacity key.
    ObsoleteEmitterOpacityKey = 0x507,
    /// Obsolete standalone emitter size key.
    ObsoleteEmitterSizeKey = 0x508,
    /// Emitter line-rendering properties.
    EmitterLineProperties = 0x509,
    /// Emitter rotation keyframes.
    EmitterRotationKeyframes = 0x50a,
    /// Emitter texture-frame keyframes.
    EmitterFrameKeyframes = 0x50b,
    /// Emitter line blur-time keyframes.
    EmitterBlurTimeKeyframes = 0x50c,
    /// Additional emitter metadata.
    EmitterExtraInfo = 0x50d,
    /// HLOD root chunk.
    Hlod = 0x700,
    /// HLOD root header.
    HlodHeader = 0x701,
    /// HLOD LOD array wrapper.
    HlodLodArray = 0x702,
    /// HLOD sub-object array header.
    HlodSubObjectArrayHeader = 0x703,
    /// HLOD sub-object record.
    HlodSubObject = 0x704,
    /// HLOD aggregate array wrapper.
    HlodAggregateArray = 0x705,
    /// HLOD proxy array wrapper.
    HlodProxyArray = 0x706,
    /// Box render-object chunk.
    Box = 0x740,
}

/// W3D parsing errors.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum W3dError {
    /// The input ended before a complete chunk header was available.
    #[error("truncated W3D chunk header at byte offset {offset}")]
    TruncatedHeader {
        /// Offset of the incomplete header.
        offset: usize,
    },
    /// A chunk declares a payload larger than its containing region.
    #[error("W3D chunk at byte offset {offset} declares {declared} bytes, only {remaining} remain")]
    ChunkOutOfBounds {
        /// Offset of the chunk header.
        offset: usize,
        /// Declared payload size.
        declared: usize,
        /// Remaining bytes in the parent region.
        remaining: usize,
    },
    /// A required typed child chunk is absent.
    #[error("W3D parent chunk {parent:#x} is missing required child {child:#x}")]
    MissingRequiredChunk {
        /// Parent chunk identifier.
        parent: u32,
        /// Required child chunk identifier.
        child: u32,
    },
    /// A typed chunk header is shorter than its fixed structure.
    #[error("W3D chunk {child:#x} under {parent:#x} needs {expected} bytes, found {actual}")]
    InvalidHeaderSize {
        /// Parent chunk identifier.
        parent: u32,
        /// Child chunk identifier whose header was too short.
        child: u32,
        /// Minimum required header size in bytes.
        expected: usize,
        /// Actual available header size in bytes.
        actual: usize,
    },
    /// A hierarchy pivot array disagrees with the declared pivot count.
    #[error("W3D hierarchy pivot array does not match its declared count")]
    InvalidPivotData,
    /// Emitter property keyframe counts or payload lengths are invalid.
    #[error("W3D emitter properties have invalid keyframe counts or payload size")]
    InvalidEmitterProperties,
    /// An HLOD array disagrees with its declared sub-object count.
    #[error("W3D HLOD array disagrees with its declared count")]
    InvalidHlodArray,
    /// Animation samples contain invalid channel dimensions or frame references.
    #[error("W3D animation channel dimensions or frame references are invalid")]
    InvalidAnimationChannel,
    /// A mesh collision tree contains inconsistent polygon or node references.
    #[error("W3D mesh AAB tree data is inconsistent")]
    InvalidAabTree,
    /// A material table or pass count disagrees with its declared inventory.
    #[error("W3D material inventory does not match decoded tables")]
    InvalidMaterialInventory,
    /// A material pass references an entry outside a related table.
    #[error("W3D material chunk {chunk:#x} references id {index}, table has {count} entries")]
    InvalidMaterialReference {
        /// Chunk containing the invalid index.
        chunk: u32,
        /// Referenced table index.
        index: u32,
        /// Number of entries in the referenced table.
        count: usize,
    },
    /// A fixed-record W3D array has an invalid byte length.
    #[error(
        "W3D chunk {child:#x} under {parent:#x} has {actual} bytes; expected records of {element_size} bytes"
    )]
    InvalidArraySize {
        /// Parent object chunk identifier.
        parent: u32,
        /// Chunk identifier for the malformed array.
        child: u32,
        /// Expected size of each fixed-size array record.
        element_size: usize,
        /// Actual byte length of the array payload.
        actual: usize,
    },
    /// A triangle references a UV index beyond the decoded texture-coordinate array.
    #[error("W3D triangle {triangle} references UV {index}, but mesh has {texcoord_count} UVs")]
    InvalidTextureCoordinateIndex {
        /// Index of the malformed triangle.
        triangle: usize,
        /// UV index referenced by the triangle.
        index: u32,
        /// Number of decoded texture coordinates.
        texcoord_count: usize,
    },
    /// A triangle references a vertex beyond the mesh inventory.
    #[error(
        "W3D triangle {triangle} references vertex {index}, but mesh has {vertex_count} vertices"
    )]
    InvalidVertexIndex {
        /// Index of the malformed triangle.
        triangle: usize,
        /// Vertex index referenced by the triangle.
        index: u32,
        /// Number of vertices declared by the mesh header.
        vertex_count: u32,
    },
    /// The nested chunk hierarchy exceeds the parser safety limit.
    #[error("W3D chunk nesting exceeds the limit of {MAX_CHUNK_DEPTH}")]
    NestingTooDeep,
    /// The file contains more chunks than the parser safety limit.
    #[error("W3D file exceeds the limit of {MAX_CHUNK_COUNT} chunks")]
    TooManyChunks,
}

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
        let (children, data) = if header.is_container() {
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
