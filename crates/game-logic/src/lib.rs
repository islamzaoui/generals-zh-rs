//! Deterministic `GeneralsMD` (Zero Hour) simulation: `GameLogic`, `Object`, `Modules`,
//! `PartitionManager`, `Pathfinder`, and `ScriptEngine`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

/// Fixed simulation tick rate (30 Hz, matching `LOGICFRAMES_PER_SECOND`).
pub const LOGIC_FRAMES_PER_SECOND: u32 = 30;

/// Simulation frame index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LogicFrame(pub u32);
