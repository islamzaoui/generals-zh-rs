//! W3D parsing and decoding error types.
//!
//! The errors are shared by the chunk parser and every typed render-object
//! decoder so callers can distinguish malformed input from unsupported data.

use crate::{MAX_CHUNK_COUNT, MAX_CHUNK_DEPTH};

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
