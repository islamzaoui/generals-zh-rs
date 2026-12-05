//! `ObjectCreationList` blocks from `ObjectCreationList.ini`.
//!
//! Ported from: `GeneralsMD/Code/GameEngine/Source/GameLogic/Object/ObjectCreationList.cpp`.
//! Each row of `TheObjectCreationListFieldParse` names a nugget (`CreateObject`, `DeliverPayload`,
//! `ApplyRandomForce`, …) whose callback reads a shared table
//! ({`PutInContainer`, `ParticleSystem`, `Count`, `Offset`, `Disposition`, `MinLifetime`,
//! `MaxLifetime`, `Fade*`, `SpreadFormation`, `PreserveLayer`, `OrientInForceDirection`,
//! `IgnorePrimaryObstacle`, `ExtraBounciness`, `ExtraFriction`, `SpinRate`, `YawRate`,
//! `RollRate`, `PitchRate`, `Min/MaxForce*`, `Min/MaxDistance*Formation`}) plus its own rows.
//!
//! The shared rows are typed here. The per-kind rows stay in [`OclNugget::entries`] until the
//! OCL consumers land with the object-creation port in Phase 4.4, and the nugget token itself is
//! preserved so those tables can be attached without a reparse.

use sage_ini::IniEntry;

use crate::ini::nested::{NestedBlock, NestedError, parse_nested};
use crate::ini::value::{
    FieldError, parse_bool, parse_coord3, parse_duration_frames, parse_int, parse_real, parse_text,
};

/// One nugget of an object-creation list.
#[derive(Debug, Clone, PartialEq)]
// Each flag is an independent row of the upstream nugget tables.
#[allow(clippy::struct_excessive_bools)]
pub struct OclNugget {
    /// Nugget token from the nested block header, preserved verbatim.
    pub kind: String,
    /// Objects the nugget creates (`ObjectNames`, one or more tokens).
    pub object_names: Vec<String>,
    /// Particle system spawned with the debris (`ParticleSystem`).
    pub particle_system: String,
    /// Container the created objects are placed in (`PutInContainer`).
    pub put_in_container: String,
    /// Objects to generate (`Count`).
    pub count: i32,
    /// Spawn offset (`Offset`).
    pub offset: [f32; 3],
    /// Minimum lifetime in logic frames (`MinLifetime`).
    pub min_lifetime_frames: u32,
    /// Maximum lifetime in logic frames (`MaxLifetime`).
    pub max_lifetime_frames: u32,
    /// Fade the objects in (`FadeIn`).
    pub fade_in: bool,
    /// Fade the objects out (`FadeOut`).
    pub fade_out: bool,
    /// Fade duration in logic frames (`FadeTime`).
    pub fade_frames: u32,
    /// Sound played during the fade (`FadeSound`).
    pub fade_sound: String,
    /// Keep the object's layer (`PreserveLayer`).
    pub preserve_layer: bool,
    /// Spread created objects into a formation (`SpreadFormation`).
    pub spread_formation: bool,
    /// Orient the object along the force direction (`OrientInForceDirection`).
    pub orient_in_force_direction: bool,
    /// Ignore the primary obstacle when placing (`IgnorePrimaryObstacle`).
    pub ignore_primary_obstacle: bool,
    /// Extra bounciness (`ExtraBounciness`).
    pub extra_bounciness: f32,
    /// Extra friction per second (`ExtraFriction`).
    pub extra_friction: f32,
    /// Nested sub-nuggets (`DeliverPayload` carries one).
    pub children: Vec<OclNugget>,
    /// Fields this table does not type, in source order.
    pub entries: Vec<IniEntry>,
}

impl OclNugget {
    /// Defaults matching `GenericObjectCreationNugget`'s constructor.
    #[must_use]
    pub fn new(kind: String) -> Self {
        Self {
            kind,
            object_names: Vec::new(),
            particle_system: String::new(),
            put_in_container: String::new(),
            count: 0,
            offset: [0.0, 0.0, 0.0],
            min_lifetime_frames: 0,
            max_lifetime_frames: 0,
            fade_in: false,
            fade_out: false,
            fade_frames: 0,
            fade_sound: String::new(),
            preserve_layer: true,
            spread_formation: false,
            orient_in_force_direction: false,
            ignore_primary_obstacle: false,
            extra_bounciness: 0.0,
            extra_friction: 0.0,
            children: Vec::new(),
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

/// One `ObjectCreationList` definition.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectCreationList {
    /// Definition name from the block header.
    pub name: String,
    /// Nuggets in source order.
    pub nuggets: Vec<OclNugget>,
}

/// An `ObjectCreationList` parsing failure.
#[derive(Debug, Clone, PartialEq)]
pub enum OclError {
    /// The nested INI structure was malformed.
    Nested(NestedError),
    /// A typed nugget field carried a rejected value.
    Field {
        /// Owning list name.
        list: String,
        /// Nugget token.
        kind: String,
        /// Field token.
        field: String,
        /// 1-based source line.
        line: usize,
        /// The rejected value.
        value: FieldError,
    },
}

impl std::fmt::Display for OclError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nested(error) => write!(formatter, "{error}"),
            Self::Field {
                list,
                kind,
                field,
                line,
                value,
            } => write!(
                formatter,
                "ObjectCreationList {list}: {kind}.{field} at line {line}: {value}"
            ),
        }
    }
}

impl std::error::Error for OclError {}

/// Parses every `ObjectCreationList` block in a source file.
///
/// # Errors
///
/// Returns [`OclError`] for a nested-INI failure or a rejected field value.
pub fn parse_object_creation_lists(source: &str) -> Result<Vec<ObjectCreationList>, OclError> {
    let blocks = parse_nested(source).map_err(OclError::Nested)?;
    blocks
        .iter()
        .filter(|block| block.kind.eq_ignore_ascii_case("ObjectCreationList"))
        .map(list)
        .collect()
}

fn list(block: &NestedBlock) -> Result<ObjectCreationList, OclError> {
    let name = block.name.clone().unwrap_or_default();
    let mut nuggets = Vec::with_capacity(block.children.len());
    for child in &block.children {
        nuggets.push(parse_nugget(child, &name)?);
    }
    Ok(ObjectCreationList { name, nuggets })
}

fn parse_nugget(child: &NestedBlock, list: &str) -> Result<OclNugget, OclError> {
    let mut nugget = OclNugget::new(child.kind.clone());
    let failure = |field: &str, line: usize, value: FieldError| OclError::Field {
        list: list.to_owned(),
        kind: child.kind.clone(),
        field: field.to_owned(),
        line,
        value,
    };
    for entry in &child.entries {
        let reject = |value: FieldError| failure(&entry.key, entry.line, value);
        match entry.key.to_ascii_uppercase().as_str() {
            // Upstream `parseObject` accumulates `ObjectNames` tokens; `Name` is the legacy alias.
            "OBJECTNAMES" | "NAME" => nugget.object_names.extend(entry.values.iter().cloned()),
            "PARTICLESYSTEM" => {
                nugget.particle_system = parse_text(&entry.values).map_err(reject)?;
            }
            "PUTINCONTAINER" => {
                nugget.put_in_container = parse_text(&entry.values).map_err(reject)?;
            }
            "COUNT" => nugget.count = parse_int(&entry.values).map_err(reject)?,
            "OFFSET" => nugget.offset = parse_coord3(&entry.values).map_err(reject)?,
            "MINLIFETIME" => {
                nugget.min_lifetime_frames =
                    parse_duration_frames(&entry.values).map_err(reject)?;
            }
            "MAXLIFETIME" => {
                nugget.max_lifetime_frames =
                    parse_duration_frames(&entry.values).map_err(reject)?;
            }
            "FADEIN" => nugget.fade_in = parse_bool(&entry.values).map_err(reject)?,
            "FADEOUT" => nugget.fade_out = parse_bool(&entry.values).map_err(reject)?,
            "FADETIME" => {
                nugget.fade_frames = parse_duration_frames(&entry.values).map_err(reject)?;
            }
            "FADESOUND" => nugget.fade_sound = parse_text(&entry.values).map_err(reject)?,
            "PRESERVELAYER" => nugget.preserve_layer = parse_bool(&entry.values).map_err(reject)?,
            "SPREADFORMATION" => {
                nugget.spread_formation = parse_bool(&entry.values).map_err(reject)?;
            }
            "ORIENTINFORCEDIRECTION" => {
                nugget.orient_in_force_direction = parse_bool(&entry.values).map_err(reject)?;
            }
            "IGNOREPRIMARYOBSTACLE" => {
                nugget.ignore_primary_obstacle = parse_bool(&entry.values).map_err(reject)?;
            }
            "EXTRA BOUNCINESS" | "EXTRABOUNCINESS" => {
                nugget.extra_bounciness = parse_real(&entry.values).map_err(reject)?;
            }
            "EXTRAFRICTION" => nugget.extra_friction = parse_real(&entry.values).map_err(reject)?,
            _ => nugget.entries.push(entry.clone()),
        }
    }
    for grandchild in &child.children {
        let sub_nugget = parse_nugget(grandchild, list)?;
        nugget.children.push(sub_nugget);
    }
    Ok(nugget)
}
