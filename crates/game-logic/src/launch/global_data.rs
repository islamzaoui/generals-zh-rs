//! `GameData` INI block and the global launch state built from it.
//!
//! Ported from: `Generals/Code/GameEngine/Source/Common/GlobalData.cpp`
//! (`GlobalData::s_GlobalDataFieldParseTable` and `parseGameDataDefinition`).
//!
//! Upstream keeps one writable `GlobalData` singleton whose fields the `GameData` block, the
//! command line, and the user's preferences all write into, with the command line winning. This
//! module reproduces that layering explicitly: [`GameData`] is the INI half, [`LaunchOverrides`]
//! is the command-line half, and [`GlobalData::resolve`] applies the overrides on top.
//!
//! Terrain/water fields that only the DX8 renderer consumes (`VertexWater*`, `WaterExtent*`,
//! `UseCloudPlane`, …) are carried as plain values so the INI round trip is complete; the renderer
//! port in Phase 2 decides how it reads them.

use crate::ini::value::{FieldError, parse_reference_pair};

crate::ini_block! {
    /// The `GameData` block from `GameData.ini`.
    pub struct GameData : "GameData" {
        /// Start windowed instead of fullscreen.
        "Windowed" => windowed: bool, boolean = false;
        /// Horizontal resolution in pixels.
        "XResolution" => x_resolution: i32, integer(320, 16_384) = 800;
        /// Vertical resolution in pixels.
        "YResolution" => y_resolution: i32, integer(200, 16_384) = 600;
        /// Map loaded on startup.
        "MapName" => map_name: String, text = String::new();
        /// Move hint shown on the loading screen.
        "MoveHintName" => move_hint_name: String, text = String::new();
        /// Draw tree sprites.
        "UseTrees" => use_trees: bool, boolean = true;
        /// Cap the frame rate.
        "UseFPSLimit" => use_fps_limit: bool, boolean = true;
        /// Frames per second cap.
        "FramesPerSecondLimit" => frames_per_second_limit: i32, integer(0, 1000) = 60;
        /// Chipset class used to pick static LOD defaults.
        "ChipsetType" => chipset_type: i32, integer(0, 10) = 0;
        /// Number of shell screens kept alive.
        "MaxShellScreens" => max_shell_screens: i32, integer(0, 10) = 3;
        /// Draw the cloud map.
        "UseCloudMap" => use_cloud_map: bool, boolean = true;
        /// Draw the light map.
        "UseLightMap" => use_light_map: bool, boolean = true;
        /// Bilinear terrain filtering.
        "BilinearTerrainTex" => bilinear_terrain_texture: bool, boolean = false;
        /// Trilinear terrain filtering.
        "TrilinearTerrainTex" => trilinear_terrain_texture: bool, boolean = false;
        /// Multi-pass terrain shading.
        "MultiPassTerrain" => multi_pass_terrain: bool, boolean = true;
        /// Adjust cliff textures for tiling.
        "AdjustCliffTextures" => adjust_cliff_textures: bool, boolean = true;
        /// Use three-way terrain blends.
        "Use3WayTerrainBlends" => use_three_way_terrain_blends: i32, integer(0, 2) = 0;
        /// Stretch terrain textures to the terrain grid.
        "StretchTerrain" => stretch_terrain: bool, boolean = false;
        /// Use the half-height heightmap.
        "UseHalfHeightMap" => use_half_height_map: bool, boolean = true;
        /// Leaf name of the per-user data directory; quoted upstream.
        "UserDataLeafName" => user_data_leaf_name: String, text = String::new();
        /// Draw the whole terrain at once instead of per-frame culling.
        "DrawEntireTerrain" => draw_entire_terrain: bool, boolean = false;
        /// Terrain level of detail (`TerrainLODNames`).
        "TerrainLOD" => terrain_lod: String, text = String::new();
        /// Target frame time for terrain LOD selection, in milliseconds.
        "TerrainLODTargetTimeMS" => terrain_lod_target_time_ms: i32, integer(0, 1000) = 0;
        /// Right mouse button always scrolls the camera.
        "RightMouseAlwaysScrolls" => right_mouse_always_scrolls: bool, boolean = false;
        /// Draw the water plane.
        "UseWaterPlane" => use_water_plane: bool, boolean = true;
        /// Draw the cloud plane.
        "UseCloudPlane" => use_cloud_plane: bool, boolean = true;
        /// Downwind angle used by wind effects, in degrees.
        "DownwindAngle" => downwind_angle: f32, angle = 0.0;
        /// Use shadow volumes.
        "UseShadowVolumes" => use_shadow_volumes: bool, boolean = false;
        /// Use shadow decals.
        "UseShadowDecals" => use_shadow_decals: bool, boolean = true;
        /// Texture reduction factor applied at load time.
        "TextureReductionFactor" => texture_reduction_factor: i32, integer(0, 8) = 0;
        /// Draw the behind-building marker.
        "UseBehindBuildingMarker" => use_behind_building_marker: bool, boolean = true;
        /// Water plane X position.
        "WaterPositionX" => water_position_x: f32, decimal(-1_000_000.0, 1_000_000.0) = 0.0;
        /// Water plane Y position.
        "WaterPositionY" => water_position_y: f32, decimal(-1_000_000.0, 1_000_000.0) = 0.0;
        /// Water plane Z position.
        "WaterPositionZ" => water_position_z: f32, decimal(-1_000_000.0, 1_000_000.0) = 0.0;
        /// Water plane X extent.
        "WaterExtentX" => water_extent_x: f32, decimal(0.0, 1_000_000.0) = 0.0;
        /// Water plane Y extent.
        "WaterExtentY" => water_extent_y: f32, decimal(0.0, 1_000_000.0) = 0.0;
        /// Water render type index.
        "WaterType" => water_type: i32, integer(0, 10) = 0;
        /// Water edge feathering width.
        "FeatherWater" => feather_water: i32, integer(0, 100) = 0;
        /// Draw the soft water edge.
        "ShowSoftWaterEdge" => show_soft_water_edge: bool, boolean = true;
    }
}

/// Largest supported window dimension; matches the [`GameData`] field clamps.
pub const MAX_RESOLUTION: i32 = 16_384;

/// A `Width x Height` render resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    /// Horizontal pixels.
    pub width: i32,
    /// Vertical pixels.
    pub height: i32,
}

impl Resolution {
    /// Builds a resolution, clamping each axis into the supported range.
    #[must_use]
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.clamp(320, MAX_RESOLUTION),
            height: height.clamp(200, MAX_RESOLUTION),
        }
    }
}

/// Parses an upstream `1024x768` resolution string (`OptionPreferences::getResolution`).
///
/// # Errors
///
/// Returns [`FieldError::Arity`] when the value is not `WIDTHxHEIGHT` and
/// [`FieldError::Integer`] when an axis is not numeric.
pub fn parse_resolution(value: &str) -> Result<Resolution, FieldError> {
    let (width, height) = value.split_once(['x', 'X']).ok_or(FieldError::Arity(1))?;
    let width = width
        .trim()
        .parse::<i32>()
        .map_err(|_| FieldError::Integer(value.to_owned()))?;
    let height = height
        .trim()
        .parse::<i32>()
        .map_err(|_| FieldError::Integer(value.to_owned()))?;
    Ok(Resolution::new(width, height))
}

/// Command-line values that override the `GameData` block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchOverrides {
    /// `-win` / `-fullscreen` (windowed wins over fullscreen, as upstream).
    pub windowed: Option<bool>,
    /// `-xres`.
    pub x_resolution: Option<i32>,
    /// `-yres`.
    pub y_resolution: Option<i32>,
    /// `-map`.
    pub map_name: Option<String>,
    /// `-mod`.
    pub mod_name: Option<String>,
}

impl LaunchOverrides {
    /// Builds the overrides from parsed command-line switches.
    #[must_use]
    pub fn from_command_line(command_line: &crate::launch::CommandLine) -> Self {
        Self {
            windowed: command_line.windowed,
            x_resolution: command_line.x_resolution,
            y_resolution: command_line.y_resolution,
            map_name: command_line.map.clone(),
            mod_name: command_line.mod_name.clone(),
        }
    }
}

/// The effective global data: the INI block with the command line applied on top.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalData {
    /// Values from the `GameData` block.
    pub game_data: GameData,
    /// Command-line overrides already applied to `game_data`.
    pub overrides: LaunchOverrides,
}

impl GlobalData {
    /// Applies `overrides` to `game_data` and records them.
    #[must_use]
    pub fn resolve(game_data: GameData, overrides: LaunchOverrides) -> Self {
        let mut resolved = game_data;
        if let Some(windowed) = overrides.windowed {
            resolved.windowed = windowed;
        }
        if let Some(width) = overrides.x_resolution {
            resolved.x_resolution = width.clamp(320, MAX_RESOLUTION);
        }
        if let Some(height) = overrides.y_resolution {
            resolved.y_resolution = height.clamp(200, MAX_RESOLUTION);
        }
        if let Some(map) = overrides.map_name.as_ref() {
            resolved.map_name.clone_from(map);
        }
        Self {
            game_data: resolved,
            overrides,
        }
    }

    /// Effective render resolution.
    #[must_use]
    pub fn resolution(&self) -> Resolution {
        Resolution::new(self.game_data.x_resolution, self.game_data.y_resolution)
    }

    /// Whether the window should start windowed.
    #[must_use]
    pub fn windowed(&self) -> bool {
        self.game_data.windowed
    }

    /// Effective frame-rate cap, if the limit is enabled.
    #[must_use]
    pub fn frame_rate_limit(&self) -> Option<u32> {
        if !self.game_data.use_fps_limit || self.game_data.frames_per_second_limit <= 0 {
            return None;
        }
        u32::try_from(self.game_data.frames_per_second_limit).ok()
    }

    /// The map to load on startup, if any.
    #[must_use]
    pub fn initial_map(&self) -> Option<&str> {
        let name = self.game_data.map_name.trim();
        (!name.is_empty()).then_some(name)
    }

    /// The selected mod directory, if the command line named one.
    #[must_use]
    pub fn mod_name(&self) -> Option<&str> {
        self.overrides.mod_name.as_deref()
    }
}

/// Parses a `low high` reference pair such as the upstream `WaterPositionX/Y` companion rows.
///
/// # Errors
///
/// Returns [`FieldError::Arity`] unless exactly two values are present.
pub fn parse_pair_values(values: &[String]) -> Result<(f32, f32), FieldError> {
    parse_reference_pair(values)
}
