//! Composite and name-based transfers built on the [`Xfer`] primitive.
//!
//! Ported from: `Core/GameEngine/Source/Common/System/Xfer.cpp` (`Xfer::xferCoord3D` through
//! `Xfer::xferMatrix3D`).
//!
//! Everything that transfers a struct, a list, or a registry-named value lives here so that
//! [`Xfer`] stays object-safe and within the file-length budget. Importing [`XferExt`] gives the
//! same call syntax the C++ class has.

use sage_core::AsciiString;
use sage_math::Matrix3D;

use super::{
    Coord2D, Coord3D, DrawableId, ICoord2D, ICoord3D, IRegion2D, IRegion3D, NameSource, ObjectId,
    RGBAColorInt, RGBAColorReal, RGBColor, RealRange, Region2D, Region3D, UpgradeMask, Xfer,
    XferError, XferMode, XferVersion,
};

/// Composite and registry-named transfers, provided for every [`Xfer`] implementation.
pub trait XferExt: Xfer {
    /// Transfers a 3D coordinate.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_coord3d(&mut self, data: &mut Coord3D) -> Result<(), XferError> {
        self.xfer_real(&mut data.x)?;
        self.xfer_real(&mut data.y)?;
        self.xfer_real(&mut data.z)
    }

    /// Transfers an integer 3D coordinate.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_icoord3d(&mut self, data: &mut ICoord3D) -> Result<(), XferError> {
        self.xfer_int(&mut data.x)?;
        self.xfer_int(&mut data.y)?;
        self.xfer_int(&mut data.z)
    }

    /// Transfers a 3D region.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_region3d(&mut self, data: &mut Region3D) -> Result<(), XferError> {
        self.xfer_coord3d(&mut data.lo)?;
        self.xfer_coord3d(&mut data.hi)
    }

    /// Transfers an integer 3D region.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_iregion3d(&mut self, data: &mut IRegion3D) -> Result<(), XferError> {
        self.xfer_icoord3d(&mut data.lo)?;
        self.xfer_icoord3d(&mut data.hi)
    }

    /// Transfers a 2D coordinate.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_coord2d(&mut self, data: &mut Coord2D) -> Result<(), XferError> {
        self.xfer_real(&mut data.x)?;
        self.xfer_real(&mut data.y)
    }

    /// Transfers an integer 2D coordinate.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_icoord2d(&mut self, data: &mut ICoord2D) -> Result<(), XferError> {
        self.xfer_int(&mut data.x)?;
        self.xfer_int(&mut data.y)
    }

    /// Transfers a 2D region.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_region2d(&mut self, data: &mut Region2D) -> Result<(), XferError> {
        self.xfer_coord2d(&mut data.lo)?;
        self.xfer_coord2d(&mut data.hi)
    }

    /// Transfers an integer 2D region.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_iregion2d(&mut self, data: &mut IRegion2D) -> Result<(), XferError> {
        self.xfer_icoord2d(&mut data.lo)?;
        self.xfer_icoord2d(&mut data.hi)
    }

    /// Transfers an inclusive real range.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_real_range(&mut self, data: &mut RealRange) -> Result<(), XferError> {
        self.xfer_real(&mut data.lo)?;
        self.xfer_real(&mut data.hi)
    }

    /// Transfers a packed 32-bit color.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_color(&mut self, data: &mut u32) -> Result<(), XferError> {
        self.xfer_unsigned_int(data)
    }

    /// Transfers a three-component real color.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_rgb_color(&mut self, data: &mut RGBColor) -> Result<(), XferError> {
        self.xfer_real(&mut data.red)?;
        self.xfer_real(&mut data.green)?;
        self.xfer_real(&mut data.blue)
    }

    /// Transfers a four-component real color.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_rgba_color_real(&mut self, data: &mut RGBAColorReal) -> Result<(), XferError> {
        self.xfer_real(&mut data.red)?;
        self.xfer_real(&mut data.green)?;
        self.xfer_real(&mut data.blue)?;
        self.xfer_real(&mut data.alpha)
    }

    /// Transfers a four-component integer color.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_rgba_color_int(&mut self, data: &mut RGBAColorInt) -> Result<(), XferError> {
        self.xfer_unsigned_int(&mut data.red)?;
        self.xfer_unsigned_int(&mut data.green)?;
        self.xfer_unsigned_int(&mut data.blue)?;
        self.xfer_unsigned_int(&mut data.alpha)
    }

    /// Transfers a game object identifier.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_object_id(&mut self, data: &mut ObjectId) -> Result<(), XferError> {
        self.xfer_int(&mut data.0)
    }

    /// Transfers a client drawable identifier.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_drawable_id(&mut self, data: &mut DrawableId) -> Result<(), XferError> {
        self.xfer_int(&mut data.0)
    }

    /// Transfers raw bytes.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_user(&mut self, data: &mut [u8]) -> Result<(), XferError> {
        self.xfer_implementation(data)
    }

    /// Transfers `count` reals through a temporary buffer.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_reals(&mut self, values: &mut [f32]) -> Result<(), XferError> {
        for value in values {
            self.xfer_real(value)?;
        }
        Ok(())
    }

    /// Transfers a list of game object identifiers, version 1.
    ///
    /// Upstream has separate `xferSTLObjectIDVector` and `xferSTLObjectIDList` methods; both use
    /// the same version/count/payload framing, and Rust models both containers as `Vec`.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ListNotEmpty`] when loading into a populated list, or
    /// [`XferError::InvalidParameters`] when the list exceeds the 16-bit count.
    fn xfer_object_id_list(&mut self, ids: &mut Vec<ObjectId>) -> Result<(), XferError> {
        let current: XferVersion = 1;
        let mut version = current;
        self.xfer_version(&mut version, current)?;
        let mut count = u16::try_from(ids.len())
            .map_err(|_| XferError::InvalidParameters("object id list exceeds the 16-bit count"))?;
        self.xfer_unsigned_short(&mut count)?;
        if self.is_writing() {
            for id in ids.iter_mut() {
                self.xfer_object_id(id)?;
            }
        } else if self.mode() == XferMode::Load {
            if !ids.is_empty() {
                return Err(XferError::ListNotEmpty("object id list"));
            }
            for _ in 0..count {
                let mut id = ObjectId::default();
                self.xfer_object_id(&mut id)?;
                ids.push(id);
            }
        } else {
            return Err(XferError::ModeUnknown);
        }
        Ok(())
    }

    /// Transfers a list of signed integers, version 1.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ListNotEmpty`] when loading into a populated list, or
    /// [`XferError::InvalidParameters`] when the list exceeds the 16-bit count.
    fn xfer_int_list(&mut self, values: &mut Vec<i32>) -> Result<(), XferError> {
        let current: XferVersion = 1;
        let mut version = current;
        self.xfer_version(&mut version, current)?;
        let mut count = u16::try_from(values.len())
            .map_err(|_| XferError::InvalidParameters("int list exceeds the 16-bit count"))?;
        self.xfer_unsigned_short(&mut count)?;
        if self.is_writing() {
            for value in values.iter_mut() {
                self.xfer_int(value)?;
            }
        } else if self.mode() == XferMode::Load {
            if !values.is_empty() {
                return Err(XferError::ListNotEmpty("int list"));
            }
            for _ in 0..count {
                let mut value = 0;
                self.xfer_int(&mut value)?;
                values.push(value);
            }
        } else {
            return Err(XferError::ModeUnknown);
        }
        Ok(())
    }

    /// Transfers an upgrade mask as its set upgrade names, version 1.
    ///
    /// Saves and loads use names so that inserting an upgrade in `Upgrade.ini` does not skew the
    /// stored bits; CRC mode folds in the raw 16-byte mask.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::UnknownString`] when a loaded upgrade name is not registered.
    fn xfer_upgrade_mask(
        &mut self,
        mask: &mut UpgradeMask,
        names: &dyn NameSource,
    ) -> Result<(), XferError> {
        let current: XferVersion = 1;
        let mut version = current;
        self.xfer_version(&mut version, current)?;
        if self.mode() == XferMode::Save {
            let set: Vec<i32> = (0..names.upgrade_count())
                .filter_map(|index| i32::try_from(index).ok())
                .filter(|index| mask.is_set(*index))
                .collect();
            let mut count = u16::try_from(set.len()).map_err(|_| {
                XferError::InvalidParameters("upgrade mask exceeds the 16-bit count")
            })?;
            self.xfer_unsigned_short(&mut count)?;
            for index in set {
                let mut name = AsciiString::from(
                    names
                        .upgrade_name(index)
                        .ok_or_else(|| XferError::UnknownString(format!("upgrade bit {index}")))?,
                );
                self.xfer_ascii_string(&mut name)?;
            }
        } else if self.mode() == XferMode::Load {
            let mut count = 0_u16;
            self.xfer_unsigned_short(&mut count)?;
            mask.clear();
            for _ in 0..count {
                let mut name = AsciiString::new();
                self.xfer_ascii_string(&mut name)?;
                let text = name.to_string_lossy().into_owned();
                let index = names
                    .find_upgrade(&text)
                    .ok_or(XferError::UnknownString(text))?;
                mask.set(index);
            }
        } else if self.mode() == XferMode::Crc {
            self.xfer_implementation(mask.as_bytes_mut())?;
        } else {
            return Err(XferError::ModeUnknown);
        }
        Ok(())
    }

    /// Transfers one science, by name for saves and loads and by value for CRC.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::UnknownString`] when a loaded science name is not registered.
    fn xfer_science_type(
        &mut self,
        science: &mut i32,
        names: &dyn NameSource,
    ) -> Result<(), XferError> {
        if self.mode() == XferMode::Save {
            let mut name = AsciiString::from(
                names
                    .science_name(*science)
                    .ok_or_else(|| XferError::UnknownString(format!("science {science}")))?,
            );
            self.xfer_ascii_string(&mut name)
        } else if self.mode() == XferMode::Load {
            let mut name = AsciiString::new();
            self.xfer_ascii_string(&mut name)?;
            let text = name.to_string_lossy().into_owned();
            *science = names
                .find_science(&text)
                .ok_or(XferError::UnknownString(text))?;
            Ok(())
        } else if self.mode() == XferMode::Crc {
            self.xfer_int(science)
        } else {
            Err(XferError::ModeUnknown)
        }
    }

    /// Transfers a science list, version 1.
    ///
    /// Loading clears the list first, matching the upstream `xferScienceVec` comment about
    /// objects that already hold sciences on creation.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::UnknownString`] when a loaded science name is not registered, or
    /// [`XferError::InvalidParameters`] when the list exceeds the 16-bit count.
    fn xfer_science_vec(
        &mut self,
        sciences: &mut Vec<i32>,
        names: &dyn NameSource,
    ) -> Result<(), XferError> {
        let current: XferVersion = 1;
        let mut version = current;
        self.xfer_version(&mut version, current)?;
        let mut count = u16::try_from(sciences.len())
            .map_err(|_| XferError::InvalidParameters("science list exceeds the 16-bit count"))?;
        self.xfer_unsigned_short(&mut count)?;
        if self.is_writing() {
            for science in sciences.iter_mut() {
                self.xfer_science_type(science, names)?;
            }
        } else if self.mode() == XferMode::Load {
            sciences.clear();
            for _ in 0..count {
                let mut science = 0;
                self.xfer_science_type(&mut science, names)?;
                sciences.push(science);
            }
        } else {
            return Err(XferError::ModeUnknown);
        }
        Ok(())
    }

    /// Transfers one kind-of bit, by name for saves and loads and by value for CRC.
    ///
    /// An unknown name on load leaves the value untouched, matching `xferKindOf`.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::UnknownString`] when saving a bit with no registered name.
    fn xfer_kind_of(&mut self, kind_of: &mut i32, names: &dyn NameSource) -> Result<(), XferError> {
        let current: XferVersion = 1;
        let mut version = current;
        self.xfer_version(&mut version, current)?;
        if self.mode() == XferMode::Save {
            let mut name = AsciiString::from(
                names
                    .kind_of_name(*kind_of)
                    .ok_or_else(|| XferError::UnknownString(format!("kind-of {kind_of}")))?,
            );
            self.xfer_ascii_string(&mut name)
        } else if self.mode() == XferMode::Load {
            let mut name = AsciiString::new();
            self.xfer_ascii_string(&mut name)?;
            let text = name.to_string_lossy().into_owned();
            if let Some(index) = names.find_kind_of(&text) {
                *kind_of = index;
            }
            Ok(())
        } else if self.mode() == XferMode::Crc {
            self.xfer_int(kind_of)
        } else {
            Err(XferError::ModeUnknown)
        }
    }

    /// Transfers a 3x4 affine matrix, version 1, as three rows of four reals.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::ModeUnknown`] for [`XferMode::Invalid`].
    fn xfer_matrix3d(&mut self, matrix: &mut Matrix3D) -> Result<(), XferError> {
        let current: XferVersion = 1;
        let mut version = current;
        self.xfer_version(&mut version, current)?;
        let mut rows = [[0.0_f32; 4]; 3];
        if self.is_writing() {
            for (index, row) in rows.iter_mut().enumerate() {
                if let Some(source) = matrix.row(index) {
                    *row = source;
                }
            }
        }
        for row in &mut rows {
            self.xfer_reals(row)?;
        }
        if self.mode() == XferMode::Load {
            *matrix = Matrix3D::from_rows(rows);
        }
        Ok(())
    }

    /// Transfers a map name.
    ///
    /// The upstream `realMapPathToPortableMapPath` translation is owned by `GameState` and lands
    /// with Phase 4.9; until then this is the plain ASCII transfer that CRC mode uses.
    ///
    /// # Errors
    ///
    /// Propagates the string transfer failure.
    fn xfer_map_name(&mut self, name: &mut AsciiString) -> Result<(), XferError> {
        self.xfer_ascii_string(name)
    }
}

impl<T: Xfer + ?Sized> XferExt for T {}
