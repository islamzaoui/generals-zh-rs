# Generals: Zero Hour — Rust Porting Plan

**Reference Baseline**: [`TheSuperHackers/GeneralsGameCode`](https://github.com/TheSuperHackers/GeneralsGameCode/tree/weekly-2026-11-27) (`weekly-2026-11-27`, commit `a54a976724b7d794ce348160396f55fc38a861a5`).
**Architecture & Design Docs**: See [`docs/architecture-overview.md`](docs/architecture-overview.md).

---

## Phase 0: Repository, Submodule & Workspace Setup

- [x] Initialize Rust monorepo workspace with kebab-case crates (`Cargo.toml`, `.gitignore`, CI workflow).
- [x] Add `AGENTS.md`, `plan.md`, and `/docs` technical specifications.
- [x] Clone `TheSuperHackers/GeneralsGameCode` into `external/generals-game-code` pinned to `a54a976724b7d794ce348160396f55fc38a861a5` ([`external/README.md`](external/README.md)); verified the tracked submodule gitlink resolves to this exact commit.
- [x] Verify local Windows 10/11 toolchain (`x86_64-pc-windows-msvc`) and Steamworks SDK redistributable setup ([`docs/steamworks-multiplayer.md`](docs/steamworks-multiplayer.md)). This requires running the checks on the target Windows machine; the GitHub workspace cannot verify locally installed Visual Studio, Rust targets, or `steam_api64.dll`.

---

## Phase 1: Core SAGE Engine Foundations (`sage-core`, `sage-math`, `sage-vfs`, `sage-ini`)

Detailed spec: [`docs/sage-engine-porting.md`](docs/sage-engine-porting.md) | [`docs/determinism-and-sync.md`](docs/determinism-and-sync.md) | [`docs/assets-and-modding.md`](docs/assets-and-modding.md)

- [x] **1.1 Deterministic Math (`sage-math`)**: Implemented WWMath-compatible `Vector2/3/4` operations, row-major `Matrix3x3`, 3x4 affine `Matrix3D`, 4x4 storage via `glam::Mat4`, quaternion operations, planes, center/extent `AABox`, `OBBox` SAT intersections, spheres, scalar math wrappers, and interpolated fast trig tables. Cross-language bit-exact GameMath parity remains a Phase 7 golden-vector validation item.
- [x] **1.2 Core Runtime & Utilities (`sage-core`)**: Implemented incremental IEEE CRC32, Windows-1252 `AsciiString` and UTF-16 `UnicodeString` copy-on-write adapters, the three independent six-word carry-chain `GameRandom` streams, generic fixed-width `BitFlags`, retail-order `NameKeyGenerator`, and deterministic subsystem lifecycle orchestration with rollback.
- [x] **1.3 Virtual File System & `.big` Archives (`sage-vfs`)**:
  - [x] Implement `BIGF`/`BIG4` archive parser and memory-mapped reader.
  - [x] Implement standalone Windows/Steam/EA-App locator for **Generals** + **Zero Hour** asset directories.
  - [x] Implement layered mount order: `./mods/*.big` + `./mods/` loose files -> user Maps loose files -> Zero Hour archives -> Generals base archives.
- [x] **1.4 INI Parser & Data Registry (`sage-ini`)**:
  - [x] Port quoted-token handling, comments, line-aware block parsing, VFS-relative `#include`, object-like `#define` / `#undef`, include-cycle/depth checks, and `#pragma once`.
  - [x] Port all 61 upstream block type names and safe typed `FieldParse` descriptors, including all 382 `GameData.ini` fields plus `WaterSet`, `WaterTransparency`, and `Rank`.
  - [x] Register `Weather.ini` and `CommandMap.ini` block schemas with lossless raw-token field retention. Their object-specific typed callbacks and symbolic lookup tables remain a follow-on integration boundary.

### Phase 1 implementation progress

- **Phase 1.1 implementation completed:** `sage-math` now exposes WWMath vector extension traits, 3x3 and 3x4 affine matrix types, quaternion conversion/rotation/slerp, 4x4 storage, Plane classification/intersection, min/max and center/extent AABox representations, OBB separating-axis tests, sphere construction/union/transforms, scalar wrappers and generated fast trig tables. Fast tables preserve the original table sizes/interpolation/fallback behavior; tables are generated from `libm` rather than consuming the exact upstream generated C table bytes.
- **Phase 1.2 implementation completed:** `sage-core` now includes incremental IEEE CRC32, explicitly Windows-1252/UTF-16 copy-on-write strings, separate Audio/Client/Logic six-word RNG streams seeded and advanced like the pinned source, snapshot/restore and logic-state CRC, fixed-width flags, exact-case and lowercase name-key allocation starting at ID 1, retail Zero Hour startup key seeding, and ordered subsystem initialization/reset/shutdown with rollback.
- Added a read-only memory-mapped BIGF/BIG4 reader. BIGF header parsing follows the pinned upstream mixed-endian layout (archive size little-endian; file count, data offset, entry offsets and sizes big-endian). BIG4 uses the documented compatible directory layout; its fixture is synthetic because the pinned Generals/Zero Hour C++ source itself only accepts BIGF.
- **Phase 1.3 completed:** recursive loose-file and BIG archive indexing/reads; case-insensitive virtual paths; traversal rejection; Windows registry discovery for Generals/Zero Hour and Steam; Steam multi-library discovery via both legacy and current `libraryfolders.vdf` formats; EA App directory scans; CLI and `generals-zh.toml` overrides; mandatory asset-archive validation; Documents user Maps discovery; duplicate `Data/INI/INIZH.big` suppression matching the pinned CRC workaround; and startup integration in `generals-zh`. Mount precedence is mod loose files, reverse-lexically mounted mod archives, user Maps loose files, Zero Hour archives in lexical order (so PatchZH.big precedes TexturesZH.big), then Generals base archives.
- **Phase 1.4 implementation completed:** `sage-ini` now provides a VFS-backed load pipeline, source-aware tokenizer and block parser, recursive include/macro preprocessing, the pinned 61-token block registry, safe typed field descriptors, the complete 382-entry `GameData` descriptor table, and typed `WaterSet`, `WaterTransparency`, and `Rank` tables. `Weather` and `CommandMap` are recognized and preserved losslessly as raw tokens pending their game-object-specific callback tables and symbolic lookup registries.
- **Remaining verification caveat:** the Rust math layer uses `libm` software routines and generates fast lookup tables from those functions. It avoids platform `std` transcendental calls, but has not yet been proven bit-identical to the pinned `GameMath` C implementation on MSVC/Windows. Phase 7.1 must compare shared golden vectors, including edge cases and operation ordering, before claiming retail replay parity.

---

## Phase 2: SAGE Media, Platform & Rendering (`sage-platform`, `sage-w3d`, `sage-render`, `sage-audio`, `sage-video`)

Detailed spec: [`docs/sage-engine-porting.md`](docs/sage-engine-porting.md) | [`docs/cross-platform-roadmap.md`](docs/cross-platform-roadmap.md)

- [x] **2.1 Platform & Windowing (`sage-platform`)**: Complete `winit 0.30` desktop lifecycle with high-DPI logical sizing, resize/scale/focus/redraw and raw-device callbacks, shared `Arc<Window>` delivery for GPU surfaces, scheduled redraw pacing with missed-deadline catch-up, close/exit/suspend handling, and validation of window dimensions and frame intervals. Cursor capture and visibility are released on focus loss and restored on focus regain. `PlatformFileSystem` provides portable buffered and streaming I/O, atomic sibling-temp-file writes, directory enumeration, canonicalization, metadata/symlink inspection, create/remove, copy, and move operations.
- [x] **2.2 W3D Asset Loader (`sage-w3d`)**: Complete bounded IFF chunk parsing (depth and total-chunk limits) with typed decoders for `MESH`, `HIERARCHY`, classic and compressed `ANIMATION`, `HLOD`, `BOX`, and `EMITTER`. Mesh decoding covers geometry/skin channels, AAB-tree topology, material inventories, fixed-function and FX shaders, vertex materials, textures, every material pass and texture stage, per-face UV indices, and per-pass vertex color/illumination/specular data. Animation decoding covers pivots/fixups, classic and compressed vector/visibility channels, time-coded step flags, and adaptive-delta packet streams. HLOD LOD/aggregate/proxy links and emitter v1/v2 properties/keyframes are decoded. Unknown root payloads and unrecognized child chunks remain available losslessly.
- [x] **2.3 Renderer (`sage-render`)**:
  - [x] Initialize the `wgpu` adapter/device/surface, depth target, camera/model/bone/texture bind groups, and a cross-platform scene pipeline.
  - [x] Implement W3D vertex/index upload, a bounded single-bone palette path, TGA (grayscale/16/24/32-bit and RLE) and DDS (BC1/BC2/BC3 and 32-bit masked pixels) decoding/upload, W3D U/V address-clamp and mip-level attributes, heightmap mesh generation, four-layer texture splatting, dynamic water geometry, projected planar shadows, road/bridge ribbons, and sprite quad batching.
  - [x] Complete retail fixed-function material mapping (depth/blend, WW3D2-inferred fog modes, all detail operations, primary/secondary gradients, specular power; explicit W3D wire-mapper to WW3D2 runtime-ID conversion and all active mapper variants, including world-space axis and grid mappers; obsolete serialized ColorMask/FogFunc and unconsumed PostDetail* bytes are ignored; the native detail function pair is converted into WW3D2 runtime post-detail state), both native WW3D2 texture stages per pass across up to four material passes, iterative hierarchy evaluation with inherited pivot visibility, specialized scene queues, and one-frame prepared W3D submission from the live client.
- [ ] **2.4 Audio (`sage-audio`)**: Port `AudioManager` and `OpenAL`/`Miles` semantics onto `kira` (2D/3D spatial SFX, speech, music streaming, `.wav`/`.mp3`).
- [ ] **2.5 Video (`sage-video`)**: Implement video stream decoder interface (Bink `.bik` replacement/adapter) for intro and campaign briefings.

### Phase 2 implementation progress

**2.1 Platform & Windowing:** The application handler forwards window, raw-device, resize, scale-factor, focus, redraw, and suspend events; shared window ownership supports a `wgpu::Surface<'static>`. Redraw deadlines use a configurable interval (16 ms by default) and advance without accumulating missed frames. Invalid dimensions and zero-duration intervals are rejected before event-loop startup. Cursor capture is focus-aware. The platform filesystem exposes native path operations through safe Rust APIs, including streaming access and atomic file replacement. The phase tests exercise these operations on Windows and Linux.

**2.2 W3D Asset Loader:** The parser bounds nesting and total chunk count, validates every chunk boundary, and provides a bytes-to-typed-assets entry point. Mesh decoding includes all currently supported vertex channels, triangles, skin influences, collision-tree records, material/shader/FX tables, all pass and stage bindings, and per-face UV indices. Hierarchy decoding validates pivot relationships and preserves optional fixup matrices. Classic and compressed animation streams retain timing and binary-step semantics; adaptive-delta decoding handles successive 16-sample packets. HLOD aggregates/proxies and emitter v1/v2 properties and keyframes are typed. Unknown root and nested chunks are retained for forward compatibility. All fixtures are synthetic; no retail game asset corpus is available to the CI runners.

**2.3 Renderer implementation:** The WGPU path now maps the decoded WW3D2 fixed-function state (depth compare/write, color mask, source/destination blend, texturing, alpha test, primary/secondary gradients, first-stage and post-detail color/alpha operations, and the three active fog modes). Both encoded W3D mapper channels are decoded using the on-disk enum and explicitly translated to the distinct WW3D2 runtime mapper IDs. Active linear-offset, screen, environment, scale, grid, rotate, sine, step, zigzag, random, edge, bump-environment, world-space axis and grid variants are evaluated with their mapper-specific arguments; obsolete silhouette remains a UV passthrough. Mapper animation uses the frame clock, including reverse grid playback, world-space axis projection, and inherited bump offsets. The fourth mapper lane carries material shininess. Every material pass retains its two native independently bound texture stages and per-face material grouping; W3D meshes retain up to four separately indexed material passes. Hierarchy transforms are resolved iteratively (without recursion depth limits), bind transforms are validated, parent visibility is inherited by descendants, and hidden-pivot triangles are filtered from dynamic index buffers. W3D texture attributes select per-axis clamp/repeat addressing and the authored mip-level limit. The renderer exposes ordered opaque, terrain, shadow, water, and sprite queues; the game client can place prepared W3D assets into all five queues in one surface presentation, and the live desktop application now uses this single-frame submission route. The GPU implementation is covered by WGSL validation and mapping/pose unit tests. Real retail-asset visual comparison and GPU runtime checks across Windows, Linux, and macOS remain environment-level validation items.

**Verification status:** CI deliberately uses one Windows MSVC job to conserve Actions minutes. It runs Clippy over `sage-render`, `game-client`, and the live `generals-zh` executable with warnings visible (without promoting every lint to an error), then executes unit tests for those packages. Formatting and Cargo.lock synchronization are intentionally not gates. Renderer WGSL parsing/validation, material enum/color-mask tests, mapper tests, hierarchy/visibility tests, and client tests are included. The test fixtures are synthetic; runtime comparison with a retail asset corpus and GPU smoke tests on Windows/Linux/macOS remain environment-level validation items.

---

## Phase 3: SAGE UI & Localization (`sage-ui`)

Detailed spec: [`docs/game-client-ui-porting.md`](docs/game-client-ui-porting.md)

- [ ] **3.1 Localization (`generals.csf`)**: Port CSF binary string table parser (UTF-16LE + label lookup) and `GameText` manager.
- [ ] **3.2 `.wnd` Layout Parser**: Port `WindowLayout` / `GameWindow` `.wnd` script parser and hierarchical layout engine.
- [ ] **3.3 UI Gadgets & Font Rendering**: Port `PushButton`, `ListBox`, `TextEntry`, `ComboBox`, `Slider`, `CheckBox`, `RadioButton`, `StaticText`, and `MappedImage` atlas rendering.
- [ ] **3.4 Minimum Viable Boot**: Boot standalone `generals-zh` binary to the Zero Hour Main Menu with background 3D scene, audio, and cursor.

---

## Phase 4: `GeneralsMD` Game Logic (`game-logic`)

Detailed spec: [`docs/game-logic-porting.md`](docs/game-logic-porting.md) | [`docs/determinism-and-sync.md`](docs/determinism-and-sync.md)

- [ ] **4.1 Simulation Loop & World**: Port `GameLogic` fixed 30Hz step, `PartitionManager` spatial grid, `TerrainLogic`, `PolygonTrigger`, and `SidesList`/`Player`/`Team`.
- [ ] **4.2 Map Loader (`.map`)**: Port `WorldHeightMap` / `DataChunkInput` `.map` parser (heightmap, blend tiles, cliffs, objects, teams, scripts, waypoints).
- [ ] **4.3 Object & Module System**: Port `ThingTemplate`, `Object`, `ObjectCreationList`, `Weapon`, `Armor`, `Locomotor`, `Upgrade`, `Science`, and `SpecialPower`.
- [ ] **4.4 Behaviors, Updates & AI**: Port `UpdateModule`s (AIUpdate, ProductionUpdate, PhysicsBehavior,ContainModule, BodyModule, DieModule, DamageModule, CollideModule).
- [ ] **4.5 Pathfinding & Scripting**: Port `Pathfinder` (A* + flow/grid), `ScriptEngine` (map triggers/actions/conditions), `VictoryConditions`, and `SaveLoad` / `Recorder` (replay compatibility).

---

## Phase 5: `GeneralsMD` Game Client & In-Game UI (`game-client`)

Detailed spec: [`docs/game-client-ui-porting.md`](docs/game-client-ui-porting.md)

- [ ] **5.1 Drawables & Visual FX**: Port `Drawable`, `DrawModule` (`W3DModelDraw`, `W3DTankDraw`, `W3DOverlordTruckDraw`, etc.), `ParticleSystem`, `FXList`, and `Smudge`.
- [ ] **5.2 Camera & Input Translation**: Port `TacticalView`, `LookAtTranslator`, `CommandXlat`, `SelectionXlat`, `PlaceEventTranslator`, and hotkey/command-bar mapping.
- [ ] **5.3 Menus & HUD**: Port `ControlBar`, `Radar`, `InGameUI`, `SkirmishGameOptionsMenu`, `ReplayMenu`, `LoadScreen`, and `DiplomaticMenu`.

---

## Phase 6: Steamworks Multiplayer (`game-network`)

Detailed spec: [`docs/steamworks-multiplayer.md`](docs/steamworks-multiplayer.md)

- [ ] **6.1 Preserve Online & Network destinations**: Keep the **Online** screen; route the Main Menu **Multiplayer** button to **Online**. Keep the separate **Network** screen and its existing local/direct networking behavior unchanged.
- [ ] **6.2 Steamworks SDK Integration (Online only)**: Initialize `steamworks::Client`, handle `AppId`, Steam Overlay callbacks, and friend rich presence for Online. Do not change Network mode.
- [ ] **6.3 Online Steam Lobbies & Matchmaking**: Implement lobby creation, public lobby browser (`Matchmaking::request_lobby_list`), Steam friend invites, lobby chat, and map/slot/faction sync via lobby metadata and callbacks.
- [ ] **6.4 Online Lockstep Transport**: Carry `ConnectionManager` / `FrameDataManager` lockstep commands and CRC verification over Steam Networking Sockets / Steam Datagram Relay. Keep the separate Network mode transport unchanged.

---

## Phase 7: Integration, Replay Parity & Cross-Platform Hardening

Detailed spec: [`docs/determinism-and-sync.md`](docs/determinism-and-sync.md) | [`docs/cross-platform-roadmap.md`](docs/cross-platform-roadmap.md)

- [ ] **7.1 Replay Desync Testing**: Run retail Zero Hour 1.04 / `TheSuperHackers` test replays headlessly and verify zero CRC mismatch.
- [ ] **7.2 Mod Compatibility**: Verify popular `.big` and loose-file mods loaded from `./mods/`.
- [ ] **7.3 Cross-Platform Validation**: Verify Linux/macOS builds and document Android touch/input & GLES/Vulkan surface hooks.
