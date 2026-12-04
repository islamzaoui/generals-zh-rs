# Game Logic Porting Guide (Phase 4)

Reference: `external/generals-game-code/GeneralsMD/Code/GameEngine/Source/GameLogic/`

## 1. Fixed-Timestep Simulation

- SAGE runs game logic at **30 logic frames per second** (`LOGICFRAMES_PER_SECOND = 30`, ~33.33ms per frame).
- `GameLogic::update()` advances:
  1. `Network` / `Recorder` command dispatch for the current `LogicFrame`.
  2. `ScriptEngine` triggers & actions.
  3. `PartitionManager` spatial queries.
  4. `Object` updates (all active `UpdateModule`s in deterministic `ObjectID` order).
  5. `Weapon` / `Damage` / `Die` resolution.
  6. `Pathfinder` incremental requests.

## 2. Object & Module Architecture in Rust

In C++, `Object` holds lists of `BehaviorModule` (`UpdateModule`, `BodyModule`, `DieModule`, `DamageModule`, `CollideModule`, `ContainModule`, `CreateModule`).
In Rust, avoid `Rc<RefCell<...>>` graphs:
- Store `Object`s in a deterministic generational arena (`ObjectArena` indexed by `ObjectID(u32)`).
- Store module state either as typed component vectors or an enum-dispatched `BehaviorModule` list per `Object`.
- Pass a mutable `WorldContext` (or split borrows) during `update()` so modules can query `PartitionManager`, spawn objects, and emit `ClientEvent`s without aliasing panics.

## 3. `.map` Binary Format

Port `WorldHeightMap::readFromFile` (`DataChunkInput` chunk stream):
- `HeightMapData`: grid width, height, border size, elevations (`u8` / `i16`).
- `BlendTileData`: texture indices, blend info, cliff state (including `TheSuperHackers` PR #3634 cliff-state retail compatibility fix).
- `ObjectsList`: placed map objects, properties (`Dict`), waypoints.
- `PolygonTriggers` (including version 4 retail compatibility from PR #3634).
- `Scripts` / `SidesList` / `Teams`.
