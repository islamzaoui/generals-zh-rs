# Game Logic Porting Guide (Phase 4)

Reference (look in both trees, they split the code):
- `external/generals-game-code/Core/GameEngine/Source/GameLogic/`
- `external/generals-game-code/GeneralsMD/Code/GameEngine/Source/GameLogic/` (`AI/`, `Object/`, `ScriptEngine/`, `System/GameLogic.cpp`)
- Shared infrastructure: `Core/GameEngine/Source/Common/System/Xfer*.cpp`, `Snapshot.cpp`, `Common/Dict.cpp`, `Common/Thing/`, `Common/RTS/`

Non-retail rule: wherever the source uses `#if RETAIL_COMPATIBLE_*` (`CRC`, `XFER_SAVE`, `PATHFINDING`, `PATHFINDING_ALLOCATION`, `AIGROUP`, `CIRCLE_FILL_ALGORITHM`, `DATA`, `GAME`), port the non-retail (`#else`) behavior. Retail save/replay/network compatibility is not a goal.


## Player Templates and Faction Identity

The pinned PlayerTemplate field table is in `GeneralsMD/Code/GameEngine/Source/Common/RTS/PlayerTemplate.cpp`, with the public data/accessors in `GeneralsMD/Code/GameEngine/Include/Common/PlayerTemplate.h`. The Rust `ini::tables::player_template` module now parses the typed identity fields used by the game/client boundary: Side, BaseSide, PlayableSide, DisplayName, StartingBuilding/StartingUnit0–9, IntrinsicSciences, observer/old-faction flags, science-purchase metadata, and the faction image/label names. The upstream constructor defaults for observer, playable-side, old-faction, science purchase points, and shortcut-button count are preserved.

`PlayerTemplateStore` keeps source-order entries and updates a duplicate named template in place, matching the upstream store. Each record retains its original `IniBlock` and unknown-field diagnostics, so callback fields such as StartMoney and ProductionCostChange are not silently discarded while their dedicated parsers are still pending. The parser exposes case-insensitive name and playable-side lookups.

The runtime Player identity slice now lives in `game_logic::player`: it validates the 16 fixed slots, copies Side/BaseSide from the selected template, initializes the player type as computer-controlled, and marks observer players dead at initialization. It intentionally does not model money/color, relationship maps, squads, AI, upgrades, build lists, or ownership of objects.

The map-side container now lives in `game_logic::sides_list`. It stores separate side/team Dict records, builds the default side and singleton team from a template name, and implements the core prepare-for-skirmish snapshot/prune sequence (preserving the civilian side and never deleting the final active side). The core validateSides invariants are also ported: neutral-side creation, default singleton-team repair, self/unknown ally and enemy removal, player/team name collision cleanup, and invalid team-owner reparenting. BuildListInfo and ScriptList ownership, standard skirmish script-file loading, and Sides DataChunk parsing/writing and Xfer/CRC remain outstanding.

Map-driven player-template assignment, the full Player/Team systems, GameState lifecycle, and the automatic active-player-side handoff to the ControlBar remain separate Phase 4.2/4.3/5.3 work.

## Runtime Player Identity and Map Sides

The pinned Player constructor initializes a fixed player slot and calls `Player::init(nullptr)`; later `Player::init(pt)` copies `Side` and `BaseSide` from the selected PlayerTemplate, sets the controller type to computer until lobby setup changes it, and marks observers dead. The initial Rust identity port captures only those deterministic identity fields and the 16-slot index semantics from `Core/GameEngine/Include/Common/GameCommon.h`.

The pinned SidesList is a distinct map subsystem. Each SidesInfo and TeamsInfo owns a Dict; player identity is not stored inside the SidesList object. The current Rust slice preserves those dictionaries, implements the fixed side capacity, and ports the map-to-skirmish side/team snapshot and non-civilian pruning order. It also implements the core `validateSides` repairs: neutral-side creation, default singleton-team repair, self/unknown ally and enemy filtering, player/team name collision removal, and invalid team-owner reparenting. Full `BuildListInfo`/`ScriptList` attachments, map DataChunk parsing, standard skirmish script loading, and SidesList Xfer/CRC remain outstanding.

## 1. Fixed-Timestep Simulation

- Logic runs at **30 frames per second**: `LOGICFRAMES_PER_SECOND = WWSyncPerSecond` (`Core/GameEngine/Include/Common/GameCommon.h`), with `WWSyncPerSecond = 30` (`Core/Libraries/Source/WWVegas/WWLib/WWCommon.h`).
- **Port the real order of `GameLogic::update()`** in `GameLogic.cpp` and do not reorder it. At the pin it is, in order (conditions and pause/state checks omitted; read the source for them):
  1. `TheScriptEngine->UPDATE()` and `TheTerrainLogic->UPDATE()`.
  2. Logic CRC generation on the CRC-interval frames (multiplayer/replay: `TheGameInfo->getCRCInterval()`; solo: `REPLAY_CRC_INTERVAL`), appended as a `MSG_LOGIC_CRC` / `MSG_LOGIC_CRC_PLAYBACK` message.
  3. `TheStatsCollector->update()`, `TheRecorder->UPDATE()`.
  4. `processCommandList(TheCommandList)`: network/recorded commands for this frame become object actions.
  5. Non-sleepy module updates (`m_normalUpdates`, only when `ALLOW_NONSLEEPY_UPDATES` is defined).
  6. The **sleepy-update heap**: modules are kept in a priority queue ordered by wake frame (and phase); each iteration takes the front update whose wake frame has arrived, calls `update()`, and re-inserts it with the sleep length it returned (`rebalanceSleepyUpdate`). Objects are **not** updated in `ObjectID` order, and every update must return a sleep length `> 0` (`UPDATE_SLEEP_NONE` = wake next frame).
  7. `TheAI->UPDATE()`, `TheBuildAssistant->UPDATE()`, `ThePartitionManager->UPDATE()`.
  8. `TheWeaponStore->UPDATE()`, `TheLocomotorStore->UPDATE()`, `TheVictoryConditions->UPDATE()`.
  9. The frame counter increments.
- The exact tie-break rules of the sleepy heap (wake frame, then phase, then insertion behavior) are part of the simulation's determinism contract. Port the heap algorithm itself rather than substituting `BinaryHeap` or a sort.

## 2. Object & Module Architecture in Rust

In C++, `Object` holds lists of `BehaviorModule` (`UpdateModule`, `BodyModule`, `DieModule`, `DamageModule`, `CollideModule`, `ContainModule`, `CreateModule`, ...).
In Rust, avoid `Rc<RefCell<...>>` graphs:
- Store `Object`s in a deterministic generational arena (`ObjectArena` indexed by `ObjectID(u32)`), preserving the C++ ID allocation order.
- Store module state either as typed component vectors or an enum-dispatched module list per `Object`.
- Pass a mutable `WorldContext` (or split borrows) during `update()` so modules can query `PartitionManager`, spawn objects, and emit `ClientEvent`s without aliasing panics.
- `ThingFactory` / `ModuleFactory` map INI template names and module tags to constructors; port them as explicit registries (no global mutable state beyond the single logic context).

## 3. Save/Load, Snapshots, Dict, Data Chunks

The C++ `Xfer` / `Snapshot` framework drives save games, CRC computation (`XferCRC`), and replay state. `Dict` (typed key/value property bags) and `DataChunk` (the `.map` and save container format) are used by everything. These are prerequisites for `.map` loading, saves, and the logic CRC, so they are scheduled before Phase 4.4 (see `plan.md`).

The Rust port may choose its own on-disk save format and version number (retail saves are not loaded) but must keep the same field coverage so a loaded game continues the same simulation.

## 4. `.map` Binary Format

Port the map loaders (`WorldHeightMap` / `DataChunkInput` chunk stream):
- `HeightMapData`: grid width, height, border size, elevations.
- `BlendTileData`: texture indices, blend info, cliff state.
- `ObjectsList`: placed map objects with `Dict` properties; waypoints.
- `PolygonTriggers`, `Scripts`, `SidesList`, `Teams`.

At the pinned commit the TheSuperHackers retail-compat fixes for cliff state and polygon-trigger version 4 (upstream PR #3634) are **not present** (they landed after `weekly-2026-11-20`). Port the format as the pinned source reads it; do not add those fixes from memory.
