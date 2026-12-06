//! Deterministic `GeneralsMD` (Zero Hour) simulation: `GameLogic`, `Object`, `Modules`,
//! `PartitionManager`, `Pathfinder`, and `ScriptEngine`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod data_chunk;
pub mod dict;
pub mod ini;
pub use sage_ini::{ini_block, ini_convert};

pub mod launch;
pub mod player;
pub mod sides_list;
pub mod xfer;

pub use data_chunk::{
    CHUNK_HEADER_BYTES, DataChunkError, DataChunkInfo, DataChunkInput, DataChunkOutput,
    DataChunkReader, DataChunkTableOfContents,
};
pub use dict::{DICT_MAX_LEN, Dict, DictDataType, DictError, DictValue};
pub use ini::tables::player_template::{
    PlayerTemplateDefinition, PlayerTemplateError, PlayerTemplateRecord, PlayerTemplateStore,
};
pub use player::{
    MAX_PLAYER_COUNT, PlayerIdentity, PlayerIndex, PlayerRoster, PlayerRosterError, PlayerType,
};
pub use sides_list::{SideInfo, SidesList, SidesListError, SidesListKeys, TeamInfo};
pub use launch::{
    CommandLine, CommandLineError, GameData, GlobalData, LaunchOverrides, OptionPreferences,
    PreferenceFile, PreferencesError, Resolution, UserPreferences,
};
pub use xfer::{
    NameSource, Snapshot, Xfer, XferBlockSize, XferCrc, XferError, XferLoad, XferMode, XferSave,
    XferVersion,
};

/// Fixed simulation tick rate (30 Hz, matching `LOGICFRAMES_PER_SECOND`).
pub use sage_ini::value::LOGIC_FRAMES_PER_SECOND;

/// Simulation frame index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LogicFrame(pub u32);
