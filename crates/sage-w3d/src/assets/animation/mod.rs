//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hanim.cpp`, `hcanim.cpp`,
//! `motchan.cpp` and `w3d_file.h`.
//! W3D hierarchy, classic animation, and compressed animation decoders.

mod channels;
mod compressed;
mod hierarchy;
mod morph;

#[allow(unused_imports)]
pub(in crate::assets) use channels::{
    decode_animation, decode_classic_bit_channels, decode_classic_channels,
};
#[allow(unused_imports)]
pub(in crate::assets) use compressed::{
    adaptive_filter, decode_adaptive_delta_channel, decode_compressed_animation,
    decode_compressed_bit_channels, decode_compressed_channels, decode_time_coded_channel,
};
pub(in crate::assets) use hierarchy::decode_hierarchy;
pub(in crate::assets) use morph::decode_morph_animation;
