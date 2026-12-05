//! `FXList` blocks from `FXList.ini`.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/FXList.cpp`. The block's field table
//! (`TheFXListFieldParse`) names one nugget per row — `Sound`, `RayEffect`, `Tracer`,
//! `LightPulse`, `ViewShake`, `TerrainScorch`, `ParticleSystem`, `FXListAtBonePos` — and each
//! nugget callback reads its own field table from the nested block, so these definitions need the
//! nested reader in [`crate::ini::nested`].
//!
//! The fields every nugget table shares are typed here. Fields that only one nugget kind reads
//! (`Length`, `Width`, `DecayAt`, `IncreaseTime`, …) stay in [`FxNugget::entries`] as ordered raw
//! entries until the FX consumers arrive with the client-effects port, and a token no nugget kind
//! knows is reported as an error rather than dropped.

use sage_ini::IniEntry;

use crate::ini::nested::{NestedBlock, NestedError, parse_nested};
use crate::ini::value::{FieldError, parse_bool, parse_int, parse_real, parse_text};

/// The nugget kinds `TheFXListFieldParse` accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxNuggetKind {
    /// `Sound`: a sound event reference.
    Sound,
    /// `RayEffect`: a ray effect reference.
    RayEffect,
    /// `Tracer`: a tracer reference.
    Tracer,
    /// `LightPulse`: a light pulse reference.
    LightPulse,
    /// `ViewShake`: a camera shake reference.
    ViewShake,
    /// `TerrainScorch`: a terrain scorch mark.
    TerrainScorch,
    /// `ParticleSystem`: a particle system reference.
    ParticleSystem,
    /// `FXListAtBonePos`: a nested FX list anchored to a bone.
    FxListAtBonePos,
}

impl FxNuggetKind {
    /// Resolves the upstream nugget token.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Self> {
        let kind = match token.to_ascii_lowercase().as_str() {
            "sound" => Self::Sound,
            "rayeffect" => Self::RayEffect,
            "tracer" => Self::Tracer,
            "lightpulse" => Self::LightPulse,
            "viewshake" => Self::ViewShake,
            "terrainscorch" => Self::TerrainScorch,
            "particlesystem" => Self::ParticleSystem,
            "fxlistatbonepos" => Self::FxListAtBonePos,
            _ => return None,
        };
        Some(kind)
    }

    /// The upstream nugget token.
    #[must_use]
    pub fn token(self) -> &'static str {
        match self {
            Self::Sound => "Sound",
            Self::RayEffect => "RayEffect",
            Self::Tracer => "Tracer",
            Self::LightPulse => "LightPulse",
            Self::ViewShake => "ViewShake",
            Self::TerrainScorch => "TerrainScorch",
            Self::ParticleSystem => "ParticleSystem",
            Self::FxListAtBonePos => "FXListAtBonePos",
        }
    }

    /// Every nugget kind, in upstream table order.
    #[must_use]
    pub fn all() -> [Self; 8] {
        [
            Self::Sound,
            Self::RayEffect,
            Self::Tracer,
            Self::LightPulse,
            Self::ViewShake,
            Self::TerrainScorch,
            Self::ParticleSystem,
            Self::FxListAtBonePos,
        ]
    }
}

/// One nugget of an FX list.
#[derive(Debug, Clone, PartialEq)]
// Each flag is an independent upstream nugget row.
#[allow(clippy::struct_excessive_bools)]
pub struct FxNugget {
    /// Nugget kind.
    pub kind: FxNuggetKind,
    /// Referenced definition name (`Name`).
    pub name: String,
    /// Bone the nugget attaches to (`BoneName`).
    pub bone_name: String,
    /// Number of copies to spawn (`Count`).
    pub count: i32,
    /// Effect radius (`Radius`).
    pub radius: f32,
    /// Spawn probability, clamped to `0.0..=1.0` (`Probability`).
    pub probability: f32,
    /// Start delay in seconds (`Delay`).
    pub delay: f32,
    /// Whether the nugget attaches to the object (`AttachToObject`).
    pub attach_to_object: bool,
    /// Whether the nugget follows the object orientation (`OrientToObject`).
    pub orient_to_object: bool,
    /// Whether the nugget is created at ground height (`CreateAtGroundHeight`).
    pub create_at_ground_height: bool,
    /// Whether the caller radius overrides the nugget radius (`UseCallersRadius`).
    pub use_callers_radius: bool,
    /// Fields this table does not type, in source order.
    pub entries: Vec<IniEntry>,
}

impl FxNugget {
    /// Defaults matching the upstream nugget constructors.
    #[must_use]
    pub fn new(kind: FxNuggetKind) -> Self {
        Self {
            kind,
            name: String::new(),
            bone_name: String::new(),
            count: 1,
            radius: 0.0,
            probability: 1.0,
            delay: 0.0,
            attach_to_object: true,
            orient_to_object: false,
            create_at_ground_height: false,
            use_callers_radius: false,
            entries: Vec::new(),
        }
    }

    /// Returns a field this table did not type, by token.
    #[must_use]
    pub fn entry(&self, key: &str) -> Option<&IniEntry> {
        self.entries
            .iter()
            .find(|entry| entry.key.eq_ignore_ascii_case(key))
    }
}

/// One `FXList` definition.
#[derive(Debug, Clone, PartialEq)]
pub struct FxList {
    /// Definition name from the block header.
    pub name: String,
    /// Nuggets in source order.
    pub nuggets: Vec<FxNugget>,
}

/// An `FXList` parsing failure.
#[derive(Debug, Clone, PartialEq)]
pub enum FxListError {
    /// The nested INI structure was malformed.
    Nested(NestedError),
    /// A nugget callback is not part of `TheFXListFieldParse`.
    UnknownNugget {
        /// Owning list name.
        list: String,
        /// The unrecognised nugget token.
        kind: String,
        /// 1-based source line.
        line: usize,
    },
    /// A typed nugget field carried a rejected value.
    Field {
        /// Owning list name.
        list: String,
        /// Nugget token.
        kind: &'static str,
        /// Field token.
        field: String,
        /// 1-based source line.
        line: usize,
        /// The rejected value.
        value: FieldError,
    },
}

impl std::fmt::Display for FxListError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nested(error) => write!(formatter, "{error}"),
            Self::UnknownNugget { list, kind, line } => {
                write!(
                    formatter,
                    "FXList {list}: unknown nugget '{kind}' at line {line}"
                )
            }
            Self::Field {
                list,
                kind,
                field,
                line,
                value,
            } => write!(
                formatter,
                "FXList {list}: {kind}.{field} at line {line}: {value}"
            ),
        }
    }
}

impl std::error::Error for FxListError {}

/// Parses every `FXList` block in a source file.
///
/// # Errors
///
/// Returns [`FxListError`] for a nested-INI failure, an unknown nugget kind, or a rejected field
/// value.
pub fn parse_fx_lists(source: &str) -> Result<Vec<FxList>, FxListError> {
    let blocks = parse_nested(source).map_err(FxListError::Nested)?;
    blocks
        .iter()
        .filter(|block| block.kind.eq_ignore_ascii_case("FXList"))
        .map(fx_list)
        .collect()
}

fn fx_list(block: &NestedBlock) -> Result<FxList, FxListError> {
    let name = block.name.clone().unwrap_or_default();
    let mut nuggets = Vec::with_capacity(block.children.len());
    for child in &block.children {
        let kind =
            FxNuggetKind::from_token(&child.kind).ok_or_else(|| FxListError::UnknownNugget {
                list: name.clone(),
                kind: child.kind.clone(),
                line: child.line,
            })?;
        nuggets.push(nugget(kind, child, &name)?);
    }
    Ok(FxList { name, nuggets })
}

fn nugget(kind: FxNuggetKind, child: &NestedBlock, list: &str) -> Result<FxNugget, FxListError> {
    let mut nugget = FxNugget::new(kind);
    let failure = |field: &str, line: usize, value: FieldError| FxListError::Field {
        list: list.to_owned(),
        kind: kind.token(),
        field: field.to_owned(),
        line,
        value,
    };
    for entry in &child.entries {
        let key = entry.key.to_ascii_uppercase();
        match key.as_str() {
            "NAME" => {
                nugget.name =
                    parse_text(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            "BONENAME" => {
                nugget.bone_name =
                    parse_text(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            "COUNT" => {
                nugget.count =
                    parse_int(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            "RADIUS" => {
                nugget.radius =
                    parse_real(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            "PROBABILITY" => {
                nugget.probability = parse_real(&entry.values)
                    .map_err(|e| failure(&entry.key, entry.line, e))?
                    .clamp(0.0, 1.0);
            }
            "DELAY" => {
                nugget.delay = parse_real(&entry.values)
                    .map_err(|e| failure(&entry.key, entry.line, e))?
                    .max(0.0);
            }
            "ATTACHTOOBJECT" => {
                nugget.attach_to_object =
                    parse_bool(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            "ORIENTTOOBJECT" => {
                nugget.orient_to_object =
                    parse_bool(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            "CREATEATGROUNDHEIGHT" => {
                nugget.create_at_ground_height =
                    parse_bool(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            "USECALLERSRADIUS" => {
                nugget.use_callers_radius =
                    parse_bool(&entry.values).map_err(|e| failure(&entry.key, entry.line, e))?;
            }
            _ => nugget.entries.push(entry.clone()),
        }
    }
    Ok(nugget)
}
