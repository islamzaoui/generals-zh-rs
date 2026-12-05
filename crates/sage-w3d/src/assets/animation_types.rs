//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h` animation records.
//! Public hierarchy and animation channel types.

use crate::W3dChunk;

/// A decoded vector channel from a classic W3D animation.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dAnimationChannel {
    /// First frame represented by this channel.
    pub first_frame: u16,
    /// Last frame represented by this channel.
    pub last_frame: u16,
    /// Number of floats in each sample.
    pub vector_len: u16,
    /// Channel type (translation, rotation, or quaternion component).
    pub flags: u16,
    /// Hierarchy pivot affected by this channel.
    pub pivot: u16,
    /// Per-frame sample vectors.
    pub values: Vec<Vec<f32>>,
}

/// A decoded channel from either W3D compressed-animation flavor.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dCompressedChannel {
    /// Hierarchy pivot affected by this channel.
    pub pivot: u16,
    /// Channel type.
    pub flags: u8,
    /// Decoded per-frame or per-key sample vectors.
    pub values: Vec<Vec<f32>>,
    /// Time values for the time-coded flavor; empty for adaptive-delta.
    pub time_codes: Vec<u32>,
    /// Whether each time-coded sample is a binary (step, not interpolated) movement.
    /// Empty for adaptive-delta channels.
    pub binary_movement: Vec<bool>,
}

/// A classic per-frame visibility or boolean channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dBitChannel {
    /// First frame represented by the channel.
    pub first_frame: u16,
    /// Last frame represented by the channel.
    pub last_frame: u16,
    /// Channel flags.
    pub flags: u16,
    /// Hierarchy pivot affected by the channel.
    pub pivot: u16,
    /// State outside the represented frame interval.
    pub default_value: bool,
    /// Decoded state for each frame from first through last.
    pub values: Vec<bool>,
}

/// A compressed time-coded visibility channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dCompressedBitChannel {
    /// Hierarchy pivot affected by the channel.
    pub pivot: u16,
    /// Channel flags.
    pub flags: u8,
    /// State outside the represented time-code entries.
    pub default_value: bool,
    /// Time values with the high state bit removed.
    pub time_codes: Vec<u32>,
    /// State associated with each time code.
    pub values: Vec<bool>,
}

/// One hierarchy pivot in bind pose.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dPivot {
    /// Pivot name.
    pub name: String,
    /// Parent pivot index; `u32::MAX` means root.
    pub parent_index: u32,
    /// Bind-pose translation.
    pub translation: [f32; 3],
    /// Bind-pose Euler angles.
    pub euler_angles: [f32; 3],
    /// Bind-pose quaternion in file order.
    pub rotation: [f32; 4],
}

/// Skeleton hierarchy and decoded bind-pose pivots.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dHierarchy {
    /// File format version.
    pub version: u32,
    /// Hierarchy name.
    pub name: String,
    /// Declared pivot count.
    pub pivot_count: u32,
    /// Hierarchy center.
    pub center: [f32; 3],
    /// Decoded pivots.
    pub pivots: Vec<W3dPivot>,
    /// Optional exporter pivot-fixup transforms, one 4x3 matrix per pivot.
    pub pivot_fixups: Vec<[[f32; 3]; 4]>,
    /// Original child chunks, including unknown extensions and pivot metadata.
    pub chunks: Vec<W3dChunk>,
}

/// Uncompressed animation header and channel chunks.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dAnimation {
    /// File format version.
    pub version: u32,
    /// Animation name.
    pub name: String,
    /// Associated hierarchy name.
    pub hierarchy_name: String,
    /// Number of frames.
    pub frame_count: u32,
    /// Frames per second.
    pub frame_rate: u32,
    /// Original animation channel chunks.
    pub channels: Vec<W3dChunk>,
    /// Fully decoded vector channels.
    pub decoded_channels: Vec<W3dAnimationChannel>,
    /// Fully decoded visibility and boolean channels.
    pub decoded_bit_channels: Vec<W3dBitChannel>,
    /// Original child chunks, including unknown extensions.
    pub chunks: Vec<W3dChunk>,
}

/// Compressed animation header and channel chunks.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dCompressedAnimation {
    /// File format version.
    pub version: u32,
    /// Animation name.
    pub name: String,
    /// Associated hierarchy name.
    pub hierarchy_name: String,
    /// Number of frames.
    pub frame_count: u32,
    /// Frames per second.
    pub frame_rate: u16,
    /// Compression flavor.
    pub flavor: u16,
    /// Original compressed channel chunks.
    pub channels: Vec<W3dChunk>,
    /// Decoded time-coded or adaptive-delta vector channels.
    pub decoded_channels: Vec<W3dCompressedChannel>,
    /// Decoded time-coded visibility channels.
    pub decoded_bit_channels: Vec<W3dCompressedBitChannel>,
    /// Original child chunks, including unknown extensions.
    pub chunks: Vec<W3dChunk>,
}
