//! Value types transferred by [`Xfer`](super::Xfer).
//!
//! These are deliberately minimal mirrors of the pinned engine types so the transfer layer can
//! be ported before the Phase 4 game models exist. `Coord3D`/`ICoord3D`/region/color shapes match
//! `Core/GameEngine/Include/Common/GameCommon.h`; `UpgradeMask` matches the non-retail
//! `BitFlags<UPGRADE_MAX_COUNT>` storage used by `xferUpgradeMask` (16 bytes in Zero Hour).

/// Single-precision 3D coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Coord3D {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
}

/// Integer 3D coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ICoord3D {
    /// X component.
    pub x: i32,
    /// Y component.
    pub y: i32,
    /// Z component.
    pub z: i32,
}

/// Single-precision 3D region.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Region3D {
    /// Low corner.
    pub lo: Coord3D,
    /// High corner.
    pub hi: Coord3D,
}

/// Integer 3D region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IRegion3D {
    /// Low corner.
    pub lo: ICoord3D,
    /// High corner.
    pub hi: ICoord3D,
}

/// Single-precision 2D coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Coord2D {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
}

/// Integer 2D coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ICoord2D {
    /// X component.
    pub x: i32,
    /// Y component.
    pub y: i32,
}

/// Single-precision 2D region.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Region2D {
    /// Low corner.
    pub lo: Coord2D,
    /// High corner.
    pub hi: Coord2D,
}

/// Integer 2D region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IRegion2D {
    /// Low corner.
    pub lo: ICoord2D,
    /// High corner.
    pub hi: ICoord2D,
}

/// Inclusive real-valued range.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RealRange {
    /// Lower bound.
    pub lo: f32,
    /// Upper bound.
    pub hi: f32,
}

/// Three-component real color.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RGBColor {
    /// Red component.
    pub red: f32,
    /// Green component.
    pub green: f32,
    /// Blue component.
    pub blue: f32,
}

/// Four-component real color.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RGBAColorReal {
    /// Red component.
    pub red: f32,
    /// Green component.
    pub green: f32,
    /// Blue component.
    pub blue: f32,
    /// Alpha component.
    pub alpha: f32,
}

/// Four-component integer color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RGBAColorInt {
    /// Red component.
    pub red: u32,
    /// Green component.
    pub green: u32,
    /// Blue component.
    pub blue: u32,
    /// Alpha component.
    pub alpha: u32,
}

/// Game object identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ObjectId(pub i32);

/// Client drawable identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DrawableId(pub i32);

/// Number of bytes in the non-retail `UpgradeMaskType` bitset.
pub const UPGRADE_MASK_BYTES: usize = 16;
/// Number of upgrade bits stored in an [`UpgradeMask`].
pub const UPGRADE_MASK_BITS: usize = UPGRADE_MASK_BYTES * 8;

/// Fixed 128-bit upgrade bitset matching the Zero Hour non-retail storage size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct UpgradeMask {
    bytes: [u8; UPGRADE_MASK_BYTES],
}

impl UpgradeMask {
    /// Creates an empty mask.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: [0; UPGRADE_MASK_BYTES],
        }
    }

    /// Clears every bit.
    pub fn clear(&mut self) {
        self.bytes = [0; UPGRADE_MASK_BYTES];
    }

    /// Sets `index`, returning `false` when the index is outside the 128-bit range.
    pub fn set(&mut self, index: i32) -> bool {
        let Some(index) = usize::try_from(index)
            .ok()
            .filter(|value| *value < UPGRADE_MASK_BITS)
        else {
            return false;
        };
        self.bytes[index / 8] |= 1 << (index % 8);
        true
    }

    /// Returns whether `index` is set.
    #[must_use]
    pub fn is_set(&self, index: i32) -> bool {
        let Some(index) = usize::try_from(index)
            .ok()
            .filter(|value| *value < UPGRADE_MASK_BITS)
        else {
            return false;
        };
        self.bytes[index / 8] & (1 << (index % 8)) != 0
    }

    /// Iterates set bit indices in ascending order.
    pub fn iter_set(&self) -> impl Iterator<Item = i32> + '_ {
        (0..UPGRADE_MASK_BITS).filter_map(move |index| {
            let index = i32::try_from(index).ok()?;
            self.is_set(index).then_some(index)
        })
    }

    /// Returns the raw 16-byte storage.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; UPGRADE_MASK_BYTES] {
        &self.bytes
    }

    /// Returns mutable raw 16-byte storage.
    #[must_use]
    pub fn as_bytes_mut(&mut self) -> &mut [u8; UPGRADE_MASK_BYTES] {
        &mut self.bytes
    }
}
