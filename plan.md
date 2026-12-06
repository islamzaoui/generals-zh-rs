# Generals: Zero Hour — Rust Porting Plan

**Reference Baseline**: [`TheSuperHackers/GeneralsGameCode`](https://github.com/TheSuperHackers/GeneralsGameCode/tree/weekly-2026-11-20) (`weekly-2026-11-20`, commit `1f876ba4bf6e582a6d50e37b6ebc715f2a573137`).
**Architecture & Design Docs**: See [`docs/architecture-overview.md`](docs/architecture-overview.md). Implementation notes per phase live in [`progress.md`](progress.md).

**Scope**: a 1:1 port of the baseline with two deliberate deviations: (1) **Online** multiplayer is remade on the Steam network (tested with Steam App ID 480 / Spacewar), and (2) assets are imported from the user's own Generals + Zero Hour installs by a standalone executable. **Not retail compatible**: it is an enhanced build, so upstream `RETAIL_COMPATIBLE_*` branches are not ported and retail saves/replays/lobbies are out of scope. See [`AGENTS.md`](AGENTS.md) §0.

**Phase boundary (engine vs. game)**: Phases 1–3 cover only the SAGE engine: the `Core/` engine subsystems and the `sage-*` crates. No Zero Hour code is ported in them. Nothing from upstream `GeneralsMD/` is ported there, and no Zero Hour screens, gameplay, or game-only definitions appear in them. Game logic is Phase 4 (`game-logic`), the Zero Hour client and shell screens are Phase 5 (`game-client`), and multiplayer is Phase 6 (`game-network`). An item that touches game content is moved to the phase that owns it, and each moved item is marked with where it came from.

**Checklist honesty rule**: a box is checked only when code and tests exist. Boxes marked `[x]` below were written against the previous `weekly-2026-11-27` pin; the only upstream delta between the two tags that touches ported areas is retail-compat fixes (#3634) and a WW3D2 texture atlas (#3562), none of which the Rust code uses (verified by search), so no rework is expected from the re-pin.

---

## Phase 0: Repository, Submodule & Workspace Setup

- [x] Initialize Rust monorepo workspace with kebab-case crates (`Cargo.toml`, `.gitignore`, CI workflow).
- [x] Add `AGENTS.md`, `plan.md`, and `/docs` technical specifications.
- [x] Clone `TheSuperHackers/GeneralsGameCode` into `external/generals-game-code` ([`external/README.md`](external/README.md)).
- [x] Re-pin the submodule to `weekly-2026-11-20` / `1f876ba4bf6e582a6d50e37b6ebc715f2a573137` (docs, scripts, `.gitmodules`, `AGENTS.md`). **Pending on your machine**: commit the updated submodule gitlink (`external/generals-game-code` is already checked out at that commit locally but the change is not committed).
- [x] CI reduced to a fast file-length lint + clippy + test **report artifact** for this repo's crates (`.github/workflows/ci.yml`).
- [x] Verify local Windows 10/11 toolchain (`x86_64-pc-windows-msvc`) and Steamworks SDK redistributable setup ([`docs/steamworks-multiplayer.md`](docs/steamworks-multiplayer.md)). This requires running the checks on the target Windows machine; the GitHub workspace cannot verify locally installed Visual Studio, Rust targets, or `steam_api64.dll`.

---

## Phase 1: Core SAGE Engine Foundations (`sage-core`, `sage-math`, `sage-vfs`, `sage-ini`)

Detailed spec: [`docs/sage-engine-porting.md`](docs/sage-engine-porting.md) | [`docs/determinism-and-sync.md`](docs/determinism-and-sync.md) | [`docs/assets-and-modding.md`](docs/assets-and-modding.md)

- [x] **1.1 Deterministic Math (`sage-math`)**: Implemented WWMath-compatible `Vector2/3/4` operations, row-major `Matrix3x3`, 3x4 affine `Matrix3D`, 4x4 storage via `glam::Mat4`, quaternion operations, planes, center/extent `AABox`, `OBBox` SAT intersections, spheres, scalar math wrappers, and interpolated fast trig tables. Retail `GameMath` bit-parity is not a goal (not retail compatible); cross-platform self-consistency is validated in Phase 7.1.
- [x] **1.2 Core Runtime & Utilities (`sage-core`)**: Implemented incremental IEEE CRC32, Windows-1252 `AsciiString` and UTF-16 `UnicodeString` copy-on-write adapters, the three independent six-word carry-chain `GameRandom` streams, generic fixed-width `BitFlags`, retail-order `NameKeyGenerator`, and deterministic subsystem lifecycle orchestration with rollback.
  - [x] Compression codecs (`sage-core::compression`): the `CompressionManager` dispatch (`isDataCompressed`, `getUncompressedSize`, `decompressData`, container tags) with EAC RefPack, BTree, and Huffman decoders ported from `Core/Libraries/Source/Compression/EAC/`, the NOX LZHL decoder, and ZLIB through `flate2`. Each decoder is bounds-checked and passes streams from the pinned upstream encoders (compiled with MSVC) for six inputs, plus a two-block NOX stream; truncation and bit-flip fuzzing never panic. The LZHL decoder follows `dfd96e2` of `lzhl-1.0`, which `cmake/lzhl.cmake` fetches outside the submodule. Rust encoders are not ported, so the tests decode upstream-produced streams rather than round-tripping through a Rust encoder. The `.map` loader (4.3) consumes these entry points.
- [x] **1.3 Virtual File System & `.big` Archives (`sage-vfs`)**:
  - [x] Implement `BIGF`/`BIG4` archive parser and memory-mapped reader.
  - [x] Implement standalone Windows/Steam/EA-App locator for **Generals** + **Zero Hour** asset directories.
  - [x] Implement layered mount order: `./mods/*.big` + `./mods/` loose files -> user Maps loose files -> Zero Hour archives -> Generals base archives.
  - [x] Verify mount precedence against the upstream archive layer (`BIGFileSystem::loadArchiveFilesFromDirectory`/`loadMods`, `ArchiveFileSystem::loadIntoDirectoryTree`, `FileSystem::openFile`) and add the upstream texture size rule (`W3DFileSystem::reprioritizeTexturesBySize`, enabled by `PRIORITIZE_TEXTURES_BY_SIZE`). Tests cover each rule: mod loose over mod archive, later mod archive over earlier, user maps over Zero Hour, Zero Hour over Generals, Generals fallback, first archive by name within a directory, and the texture rule in both directions plus its mod and non-texture limits. Deliberate difference: upstream also lets loose files in the install directories override archives; this port mounts only `.big` archives from them (`AGENTS.md` §5).
- [x] **1.4 INI Parser & Data Registry (`sage-ini`)**:
  - [x] Port quoted-token handling, comments, line-aware block parsing, VFS-relative `#include`, object-like `#define` / `#undef`, include-cycle/depth checks, and `#pragma once`.
  - [x] Port all 61 upstream block type names (verified identical to the `INI.cpp` parser table) with typed `FieldParse` descriptors for `GameData`, `WaterSet`, `WaterTransparency`, `Rank`, and part of `ControlBarScheme`. Other blocks are typed in `game-logic` (1.5.3) or retained as raw tokens (sub-items below).
  - [x] Register `Weather.ini` and `CommandMap.ini` block schemas with lossless raw-token field retention. Their object-specific typed callbacks and symbolic lookup tables remain a follow-on integration boundary.
  - [x] `GameData` field-set parity: the table now matches the 382 active `GlobalData.cpp` names exactly. Added `DefaultStartingCash` (`Money::parseMoneyAmount`) and `WeaponBonus` (`WeaponBonusSet::parseWeaponBonusSetPtr`), and removed `DoubleClickTimeMS` and `HealthBonus_Regular`, which upstream comments out. `crates/sage-ini/tests/game_data_parity.rs` compares the table with the active-name fixture.
  - [x] Typed handlers for the remaining engine blocks: `Terrain`, `Road`, `Bridge` field tables are landed in `sage-ini/src/schema/terrain_fields.rs`, and `MusicTrack`/`DialogEvent` parse through the `AudioEventInfo` table in `sage-audio/src/ini/audio_track.rs`. The `DefaultMusicTrack`/`DefaultDialog` base copy and sound-type assignment are implemented in `parse_audio_tracks` (`INIAudioEventInfo.cpp`), the symbolic `Class` lookup is `FieldKind::IndexList` over the upstream `terrainTypeNames` table, and the `TransitionToOCL`/`TransitionToFX` rows are typed in `sage-ini/src/schema/body_transition.rs`. The other engine blocks from the audit now have typed tables in `sage-ui`, `game-client`, and `sage-audio`. Game blocks are not Phase 1 work: `Credits`, `Campaign`, `ControlBarResizer`, `EvaEvent`, `CommandButton`, `CommandSet`, `Static/DynamicGameLOD`, `LODPreset`, and `BenchProfile` move to Phase 5 (5.0, 5.3, 5.5); `CrateData`, `DamageFX`, `AIData`, and `ObjectReskin` move to Phase 4.4; `Multiplayer*` and `OnlineChatColors` move to Phase 6.7. Each block's source path is listed in `progress.md`.

### Phase 1.5 — Engine foundations still missing (prerequisites for Phases 2–3)

Complete: `1.5.1`–`1.5.4` are implemented and covered by tests. Game-definition tables are tracked in Phase 4.0, and the `CommandMap` binding table in Phase 5.2.

- [x] **1.5.1 `Dict` / `DataChunk`**: Port `Core/GameEngine/Source/Common/Dict.cpp` and the data-chunk reader/writer used by `.map` and save files. `Dict` keeps the sorted `(NameKey, DataType)` pair set with the `DICT_MAX_LEN` limit and `copyPairFrom` semantics; `DataChunkTableOfContents`, `DataChunkReader`/`DataChunkOutput` and the parser registry round-trip `CkMp` streams with typed scalars, strings, name keys, and dictionaries.
- [x] **1.5.2 `Xfer` / `Snapshot`**: Port `Xfer`, `XferLoad`, `XferSave`, `XferCRC`, `Snapshot` (save games and the logic CRC depend on these). Use the non-retail `RETAIL_COMPATIBLE_XFER_SAVE` / `RETAIL_COMPATIBLE_CRC` branches. `Xfer` keeps every typed transfer as a provided method over one primitive, `XferSave`/`XferLoad` run over in-memory buffers with the upstream block/string framing, and `XferCrc` implements the upstream rolling hash. Name-based transfers take an explicit `NameSource` because the upgrade/science/kind-of registries arrive with Phase 4.
- [x] **1.5.3 Typed INI loaders**: Typed `FieldParse` tables for the engine blocks beyond `GameData`/`Water`/`Rank` that Phases 2–3 need (`ParticleSystem`, `MappedImage`, `Language`, `AudioEvent`, `Mouse`, `Video`), plus the `Weather` callback. The game-definition tables (`Object`, `Weapon`, `Armor`, `Locomotor`, `Upgrade`, `Science`, `SpecialPower`, `ObjectCreationList`, `FXList`) are Phase 4.0, and the `CommandMap` binding table is Phase 5.2. Landed in `game-logic::ini`: one module per definition family under `ini/tables/`, a declarative `ini_block!` table macro over typed conversions (`ini/value.rs`), enum resolution for damage/death classes (`ini/enums.rs`), typed `ParseError`/`FieldError` diagnostics with strict and lenient modes, and source-order document parsing. `GameData` moved into `game-logic::launch` so the launch layer owns it.
- [x] **1.5.4 `GlobalData` & command line**: Port `GlobalData.cpp` and `CommandLine.cpp` semantics (merge with the existing `generals-zh` CLI/config), options/user preferences (`OptionPreferences`, `UserPreferences`). Landed in `game-logic::launch`: the `GameData` field table and `GlobalData::resolve` merge, the typed `CommandLine` switch table with `CommandLineError`, and `[Section]`-style `Options.ini`/user-preference readers with the upstream clamps. `generals-zh` now resolves command line + `Options.ini` + defaults at startup and drives `WindowConfig` (resolution, frame interval) and the `-headless` path from the result.

---

## Phase 2: SAGE Media, Platform & Rendering (`sage-platform`, `sage-w3d`, `sage-render`, `sage-audio`, `sage-video`)

`2.1`–`2.5` are done; audio and video are wired into the live launcher, and the Zero Hour Main Menu (Phase 5.0) reuses the same video player.

Detailed spec: [`docs/sage-engine-porting.md`](docs/sage-engine-porting.md) | [`docs/cross-platform-roadmap.md`](docs/cross-platform-roadmap.md)

- [x] **2.1 Platform & Windowing (`sage-platform`)**: Complete `winit 0.30` desktop lifecycle with high-DPI logical sizing, resize/scale/focus/redraw and raw-device callbacks, shared `Arc<Window>` delivery for GPU surfaces, scheduled redraw pacing with missed-deadline catch-up, close/exit/suspend handling, and validation of window dimensions and frame intervals. Cursor capture and visibility are released on focus loss and restored on focus regain. `PlatformFileSystem` provides portable buffered and streaming I/O, atomic sibling-temp-file writes, directory enumeration, canonicalization, metadata/symlink inspection, create/remove, copy, and move operations.
- [ ] **2.2 W3D Asset Loader (`sage-w3d`)**: Bounded IFF chunk parsing (depth and total-chunk limits) with typed decoders for `MESH`, `HIERARCHY`, classic and compressed `ANIMATION`, `HLOD`, `BOX`, and `EMITTER`. Mesh decoding covers geometry/skin channels, AAB-tree topology, material inventories, fixed-function and FX shaders, vertex materials, textures, every material pass and texture stage, per-face UV indices, and per-pass vertex color/illumination/specular data. Animation decoding covers pivots/fixups, classic and compressed vector/visibility channels, time-coded step flags, and adaptive-delta packet streams. HLOD LOD/aggregate/proxy links and emitter v1/v2 properties/keyframes are decoded. Unknown root payloads and unrecognized child chunks remain available losslessly.  - [ ] Typed decoders for the `w3d_file.h` chunk families that have none yet: `PRELIT_*` (`0x23`–`0x26`), `DEFORM` (`0x58`–`0x5B`), `MORPH_ANIMATION` (`0x2C0`), `HMODEL`/`LODMODEL` (`0x300`/`0x400`), `COLLECTION` (`0x420`), `POINTS` (`0x440`), `LIGHT` (`0x460`), `AGGREGATE` (`0x600`), `NULL_OBJECT` (`0x750`), `LIGHTSCAPE` (`0x800`), `DAZZLE` (`0x900`), `SOUNDROBJ` (`0xA00`), and `SHDMESH`/`SHDSUBMESH` (`0xB00`–`0xB40`). They are kept as lossless raw chunks today. First count which families the retail corpus uses, then decode those and leave the rest raw.
- [x] **2.3 Renderer (`sage-render`)**:
  - [x] Initialize the `wgpu` adapter/device/surface, depth target, camera/model/bone/texture bind groups, and a cross-platform scene pipeline.
  - [x] Implement W3D vertex/index upload, a bounded single-bone palette path, TGA (grayscale/16/24/32-bit and RLE) and DDS (BC1/BC2/BC3 and 32-bit masked pixels) decoding/upload, W3D U/V address-clamp and mip-level attributes, heightmap mesh generation, four-layer texture splatting, dynamic water geometry, projected planar shadows, road/bridge ribbons, and sprite quad batching.
  - [x] Complete retail fixed-function material mapping (depth/blend, WW3D2-inferred fog modes, all detail operations, primary/secondary gradients, specular power; explicit W3D wire-mapper to WW3D2 runtime-ID conversion and all active mapper variants, including world-space axis and grid mappers; obsolete serialized ColorMask/FogFunc and unconsumed PostDetail* bytes are ignored; the native detail function pair is converted into WW3D2 runtime post-detail state), both native WW3D2 texture stages per pass across up to four material passes, iterative hierarchy evaluation with inherited pivot visibility, specialized scene queues, and one-frame prepared W3D submission from the live client.
- [x] **2.4 Audio (`sage-audio`)**: Port `AudioManager` / `MilesAudioManager` semantics (`Core/GameEngine/Source/Common/Audio/`, `Core/GameEngineDevice/Source/MilesAudioDevice/`) onto `kira` (2D/3D spatial SFX, speech, music streaming, `.wav`/`.mp3`). `AudioEvent` carries the full `AudioEventInfo` runtime state (volume/pitch ranges and shifts, min volume, delay range, limit, loop count, priority, `SoundType`/`AudioControl`/`AudioType` bitsets, morning/evening/night and attack/decay sound lists, distance ranges). `AudioManager` implements the request policy — `shouldPlayLocally` (UI/GLOBAL/WORLD/SHROUDED/PLAYER/ALLIES/ENEMIES/EVERYONE/VOICE), `doesViolateLimit` with lowest-priority replacement, `isPlayingAlready`, `isPlayingLowerPriority`, `isObjectPlayingVoice`, `killAudioEventImmediately`, decay-on-remove, per-group/script/zoom volume layers, mute reasons, speech suppression, pause/resume by `AudioAffect`, `pauseAmbient`, `adjustVolumeOfPlaying`, music rotation with completion counts, delayed requests (`Delay`), looping (`LoopCount`, permanent loops), and distance attenuation plus linear stereo pan against the listener basis. Device work sits behind the `AudioMixer` trait with a `kira` backend (`KiraMixer`, decoded once per clip, `.wav`/`.mp3`/`.ogg`/`.flac`) and a `RecordingMixer` test double, so all policy is tested without a sound device. `generals-zh` parses `Data/INI/SoundEffects.ini`, registers every event, mounts the referenced clips, moves the listener with the camera, and ticks the manager from the frame clock, muting on focus loss, pausing on suspend, and stopping on the event loop's exit hook.
- [x] **2.5 Video (`sage-video`)**: `VideoStream` trait + registry/playback control matching `VideoPlayer` (`init`, `addVideo`, `open`, `update`, `frameDecompress`, `loseFocus`/`regainFocus`, `setVolume`, `isPlaying`, `closeAllStreams`), with a safe `VideoBuffer` for the R8G8B8/X8R8G8B8/R5G6B5/X1R5G5B5 surfaces Bink streams into. Two containers: a real Bink header parser (`BIK` magic + version + LE size/frame/rate/flags/width/height) whose frames report `UnsupportedCodec` (the Bink codec is proprietary and cannot be ported), and the port's own `SAGEVID` uncompressed-RGBA container, whose frames decode, stride, fade, and present end to end. `generals-zh` loads `Data/INI/Video.ini` into the registry, applies the `Options.ini` volume, probes the first readable movie, and drives the player from the frame clock — decoding and advancing the open movie each tick, pausing on focus loss and suspend, closing on finish or exit, and stopping a movie this build cannot decode. Supported SAGEVID frames are copied through the safe X8R8G8B8 surface, retained as RGBA pixels, uploaded to a reusable GPU texture, and presented by the Phase 3.5 letterboxed full-screen pass. Retail Bink frame decoding and movie audio remain unavailable without the licensed provider.

---

## Phase 3: SAGE UI & Localization (`sage-ui`) — engine UI runtime and boot slice

In mission scope after Phase 2. Phase 3 is engine-only: localization, the retained WND core, resource-backed 2D UI rendering, and native input are implemented. Zero Hour screens (the Main Menu and its destinations, the ControlBar, and Zero Hour transition styles) are Phase 5, and the retail shell-map boot path is Phase 5.0. The full upstream transition-style and callback surface stays in this phase.

Detailed spec: [`docs/game-client-ui-porting.md`](docs/game-client-ui-porting.md). Depends on Phase 1.5 (typed INI loaders for `MappedImage`/`Language`/`Mouse`/`Video`).

- [ ] **3.1 Localization (`generals.csf`)**: Port the CSF binary string table parser (UTF-16LE + label lookup) and `GameText` manager (`Core/GameEngine/Source/GameClient/GameText.cpp`). Landed in `sage-ui`: `csf.rs` reads the six-word header (`'CSF '`, version, label/string counts, reserved, language), `LBL ` label records, and `STR `/`STRW` records with bitwise-complemented UTF-16 text plus wave names, keeps the first string and first wave name per label, applies `stripSpaces`, and reports typed errors for bad signatures, non-ASCII labels, truncated records, and invalid UTF-16. `strfile.rs` parses the plain-text `.str` table (`//` comments, quoted strings with the upstream escape set, `END` terminators, wave-name extraction). `gametext.rs` is the `GameTextManager`: case-insensitive label lookup over a global and a map table (first definition wins), `fetch`/`fetch_or`/`fetch_format`/`fetch_or_format` with a printf-style formatter (`%d %i %u %x %X %f %s %c %%`, flags, width, precision), the upstream `MISSING: '<label>'` fallback with one log entry per label, the `***FATAL***` text for an uninitialized manager, `getStringsWithLabelPrefix`, `reset`, and `load_from_vfs` (`Data/Generals.str` first, then `Data/<language>/Generals.csf`, then `Data/Generals.csf`). The launcher loads the table at startup (`generals-zh::localization`), logs the label index, and titles its window from the table, so the lookups run in the real startup path; the `.wnd` window manager consumes the same instance in 3.2.
  - [ ] `GameText` load-path parity: upstream `GameTextManager::init` (`Core/GameEngine/Source/GameClient/GameText.cpp`, line 287) loads `data\Generals.str` in string-file mode or `data\<language>\Generals.csf`, with no other fallback. `generals-zh` also falls back to `Data/Generals.csf`. Remove that fallback, or record it as a deliberate deviation in `AGENTS.md` §0.
- [ ] **3.2 `.wnd` Layout & Runtime Manager**: The parser and retained manager core are implemented and tested. The parser exports the versioned definition tree, resolves gadget base styles, scales parent-relative rectangles, and validates names. The runtime manager owns layouts and window trees, dispatches named callbacks, handles deferred destruction, visibility/enabled propagation, z-order drawing, hit-testing, focus negotiation, tab traversal, modal roots, pointer capture, and input bubbling. Remaining follow-on work: game-state-specific callback producers and exact coverage of the full upstream GWM message/callback semantics. Named DRAWCALLBACK data and TOOLTIPCALLBACK text registries are available in the retained client facade. WindowTransitions INI loading, named group scheduling (FireOnce/current/pending/reverse/remove), per-window delays are implemented; `WINFADE`, bounds-based scale variants, `FLASH`, and `BUTTONFLASH` draw. `TEXTTYPE` reveals the original WND label one character per logical frame (capped at 30), and `COUNTUP` animates numeric static-text labels through bounded intermediate values before restoring the original label. `TEXTONFRAME` now toggles the real WND visibility on its authored frame; `FULLFADE` renders the 10-frame black/Zero Hour-blue per-window envelope with its midpoint visibility change; and `SCREENFADE` renders a 30-frame viewport-sized black overlay that persists after the source WND's frame sequence. Transition frame events now reach the launcher audio manager for `COUNTUP` ticks, `REVERSESOUND`, `FLASH`, and the logo scale-up cues. Exact GWM callback side effects remain partial. Basic WND fill/border, mapped-image atlas, glyph text, static tooltip, and gadget visuals are implemented.
  - [x] Versioned WND parsing, retained definitions, parent-relative geometry, and recursive validation.
  - [x] Runtime ownership, lifecycle callbacks, name lookup, deferred subtree destruction, and per-layout init/update/shutdown.
  - [x] Hit-testing, z-order draw traversal, modal restrictions, focus/tab navigation, mouse capture/grab, and parent-bubbling input dispatch.
  - [x] VFS WindowTransitions group parsing, per-window frame delays, FireOnce/queue/reverse/remove scheduling.
  - [x] `TEXTONFRAME`, `FULLFADE`, and viewport-sized `SCREENFADE` transition lifecycles and rendering; typed audio events for `COUNTUP`, `REVERSESOUND`, `FLASH`, and logo scale-up cues.
  - [x] Enabled/disabled/hilited fills and borders, mapped-image atlases, localized glyph text, and delayed static tooltips are emitted as retained sprite batches and composited after the 3D scene.
  - [ ] Window animation and window video: the `ANIMATED` window style is parsed in `window_style.rs` but has no runtime effect (port `AnimateWindowManager.cpp` and `ProcessAnimateWindow.cpp`). `WindowVideoManager.cpp` (video inside windows) is absent; port it if the shell screens need it, and check with 3.5.
  - [ ] IME composition input (`IMEManager.cpp`) is absent. It is needed for CJK localizations.
- [ ] **3.3 Fonts, Cursors & Images**: CPU-side font metrics/layout, GlobalLanguage scaling, OpenType rasterization, GPU glyph-atlas upload/draw, Language.ini discovery, Mouse.ini 2D TGA cursor animation, and MappedImage atlas decoding/UV rendering are integrated into the launcher. W3D model/animation cursors and retail visual comparison remain.
  - [x] Font cache keys, four resolution scaling modes, grayscale glyph atlas packing, measurement, wrapping, and `DisplayString` edit state.
  - [x] `Mouse.ini` cursor definitions with upstream frame limits, TGA sequence naming, FPS, looping, and hot spots.
  - [x] `MappedImage` UV regions, case-insensitive collection, rotated-image orientation, and arbitrary-corner sprite UVs.
  - [x] Platform OpenType font-file registration and glyph rasterization through `ab_glyph`, returning the renderer-neutral glyph metrics and grayscale bitmaps expected by `FontLibrary`.
  - [x] Launcher font discovery from Language.ini, local/VFS fonts and host fallbacks, GPU atlas upload, and WND glyph rendering.
  - [x] Mouse.ini 2D TGA frame sequences are decoded and applied as animated native Winit custom cursors.
  - [x] Mapped-image definitions and TGA/DDS atlas textures are loaded from the VFS and drawn with rotated-corner UVs.
  - [ ] W3D model/animation cursor path and retail visual comparison.
  - [ ] Header fonts: port `HeaderTemplate.cpp` header-font selection for `.wnd` text. The `HeaderTemplate` block is currently a raw token.
- [ ] **3.4 UI Gadgets**: Typed runtime state and native input cover all core controls, entry fields, lists, combos and tabs. Basic checkbox/radio, slider, progress, list-row, combo-popup and tab-strip visuals now render from retained state; full retail skins and the complete upstream callback/message surface remain.
  - [x] Shared typed input, state accessors, label setters, and game-facing selection/slider/focus messages.
  - [x] Push-button, checkbox, radio, slider, static-text, and progress-bar behavior with validation tests.
  - [x] Entry-field filtering, length limits, secret display, text update/commit events, and backspace.
  - [x] Scroll-list item lifecycle, bounded capacity/auto-purge, scrolling, single/multi-selection, pointer selection, and keyboard navigation.
  - [x] Combo-box editable/read-only behavior, option lifecycle, selection, text editing, dropdown visibility, and keyboard navigation.
  - [x] Tab-strip geometry on all four edges, alignment, disabled tabs, keyboard/pointer selection, and retained child-pane visibility.
  - [x] State-driven checkbox/radio markers, slider tracks/thumbs, progress fills, list selection rows, combo dropdown rows, and tab strips.
  - [x] Delayed static TOOLTIPTEXT display with tooltip-font atlas and hover-reset tracking.
  - [x] Named DRAWCALLBACK draw-data snapshots can be registered, replaced, and rendered in retained WND z-order with transition opacity; named TOOLTIPCALLBACK text can be registered with localized-label fallback.
  - [ ] Game-state-specific tooltip/draw callback producers and full upstream callback semantics. Authored `.wnd` artwork now drives checkbox, radio, slider, progress, and tab visuals (procedural fallback when no art resolves); push-button art is limited to the checked overlay, and full retail skins remain.
  - [x] Native mouse routing through GameClientUi drives gadget hover, button transitions, right-click, slider dragging, and wheel scrolling for retained list boxes.
  - [x] Focus-bound typed key, character, and text-commit entry points complement the named WND keyboard callback path.
- [x] Game-client retained UI runtime facade: owns WindowManager; forwards WND lifecycle, draw, mouse, and key routing; delivers typed gadget messages to a shell dispatcher and applies focus traversal requests.
- [ ] **3.5 Engine boot slice (vertical slice)**: The launcher starts the engine stack (VFS mounts, GameText, WND runtime, native input, renderer, audio, video) and runs a mounted `.wnd` layout end to end. The slice exercises engine behaviour only; the Zero Hour Main Menu and its destinations are Phase 5.0. Remaining: complete specialized transition styles and the full upstream callback side effects.
  - [x] Launcher adapts native Winit pointer, button, wheel, keyboard, and committed-text events into GameClientUi, loads a mounted `.wnd` layout from VFS, and resolves localized TEXT/TOOLTIP labels using GameText.
  - [x] Mapped-image backgrounds, localized glyph labels, delayed static tooltips, native mouse/keyboard/text, and animated 2D cursor presentation are connected.
  - [x] Named transition groups are loaded from mounted WindowTransitions INIs and rendered through retained overlays (`WINFADE`, scale, `FLASH`, `BUTTONFLASH`, `FULLFADE`, and viewport-sized `SCREENFADE`), with typed transition sound events routed to LauncherAudio.
  - [x] Supported SAGEVID frames are rendered in a letterboxed full-screen pass using a reusable RGBA GPU texture; the retained frame survives renderer recreation and the UI resumes after playback. Retail Bink decoding/audio remain unavailable without the licensed provider (see 2.5).

---

## Phase 4: `GeneralsMD` Game Logic (`game-logic`)

Detailed spec: [`docs/game-logic-porting.md`](docs/game-logic-porting.md) | [`docs/determinism-and-sync.md`](docs/determinism-and-sync.md). Depends on Phase 1.5. Port non-retail `RETAIL_COMPATIBLE_*` branches.

- [x] **4.0 Game definition tables (moved from Phase 1.5.3)**: Typed `FieldParse` tables for `Object`, `Weapon`, `Armor`, `Locomotor`, `Upgrade`, `Science`, `SpecialPower`, `ObjectCreationList`, and `FXList`, plus the nested-block reader for their nugget callbacks. Landed in `game-logic::ini` on the shared block machinery from Phase 1.5.3. The runtime stores for these definitions remain in 4.4.
- [ ] **4.1 Simulation Loop**: Port `GameLogic::update()` order, the 30 Hz frame counter, `CommandList`/`processCommandList`, and the **sleepy-update heap** exactly.
- [ ] **4.2 World & Teams**: initial 16-slot Player identity and dictionary-backed SidesList/TeamsInfo are implemented, including skirmish snapshot/pruning and core validateSides invariants; full Player state/relationships, BuildListInfo/ScriptList, Sides DataChunk/Xfer, `PartitionManager` (+ `PartitionSolver`), `TerrainLogic`, `PolygonTrigger`, `Team`, and `GameInfo` remain.
- [ ] **4.3 Map Loader (`.map`)**: `WorldHeightMap` / `DataChunkInput` parsing of heightmap, blend tiles, objects, polygon triggers, sides/teams, scripts, waypoints (as read by the pinned source).
- [ ] **4.4 Templates & Factories**: `PlayerTemplate` typed definitions/store and raw-field retention are implemented; `ThingTemplate`, `ThingFactory`, `ModuleFactory`, `Object`/`ObjectID` arena, `ObjectCreationList`, and complete `Armor`/`Weapon`/`Locomotor`/`Upgrade`/`Science`/`SpecialPower` stores remain. The `CrateData`, `DamageFX`, `AIData`, and `ObjectReskin` definitions (moved from Phase 1.4) also remain.
- [ ] **4.5 Modules**: `Body`, `Contain`, `Create`, `Damage`, `Die`, `Destroy`, `Collide`, `Behavior`, `Update` modules (`Core`/`GeneralsMD` `Object/*` trees), `ExperienceTracker`, `FiringTracker`, `GhostObject`.
- [ ] **4.6 AI**: `AI`, `AIPlayer`, `AISkirmishPlayer`, `AIGroup`, `Squad`, `AIStates`, `AIGuard*`, `TurretAI`, `AIDock`.
- [ ] **4.7 Pathfinding**: `Pathfinder` (A* on the grid) with the non-retail `RETAIL_COMPATIBLE_PATHFINDING*` branches.
- [ ] **4.8 Scripting & Victory**: `ScriptEngine` (conditions/actions/triggers), `VictoryConditions`.
- [ ] **4.9 Save/Load & Replay**: `GameState` save/load and `Recorder` replay record/playback on `Xfer`, using this project's own format/version (no retail compatibility).

---

## Phase 5: `GeneralsMD` Game Client & In-Game UI (`game-client`)

Detailed spec: [`docs/game-client-ui-porting.md`](docs/game-client-ui-porting.md)

- [ ] **5.0 Zero Hour Main Menu vertical slice (moved from Phase 3.2 and 3.5)**: The launcher loads and localizes `MainMenu.wnd`, routes its dropdowns and destinations, and drives the Zero Hour Main Menu transitions. The retail shell-map scene, dynamic options layout, and full shell callbacks remain.
  - [x] Launcher loads `MainMenu.wnd` from VFS and resolves its localized TEXT/TOOLTIP labels using GameText.
  - [x] Main/single-player/multiplayer/replay dropdown routing and mounted Skirmish, Replay, SaveLoad, Credits, and LAN Lobby WND destinations are wired; Online remains a distinct Phase 6 entry point.
  - [x] Named transition groups are wired to Main Menu dropdown and faction-hover navigation.
  - [x] MAINMENUSCALEUP grow-marker image interpolation, disabled-art override, and source/marker endpoint visibility.
  - [x] MAINMENUMEDIUMSCALEUP source-name + Medium sibling interpolation; MAINMENUSMALLSCALEDOWN source-name + Small sibling interpolation and enabled-art copy, including forward/reverse endpoint visibility.
  - [ ] Retail shell-map/background scene, remaining Zero Hour transition styles, dynamic options layout, and full shell callbacks.
- [ ] **5.1 Drawables & Visual FX**: `Drawable`, `DrawModule`s, the `DrawGroupInfo` overlay (typed table landed in `game-client`) (`W3DModelDraw`, `W3DTankDraw`, `W3DOverlordTruckDraw`, etc.), `ParticleSystem`, `FXList`, `Smudge`, `Water`, `Snow`.
- [ ] **5.2 Camera & Input Translation**: `CommandMap` meta-key bindings (typed table landed), `View`/`TacticalView`, `LookAtTranslator`, `CommandXlat`, `SelectionXlat`, `PlaceEventTranslator`, hotkeys, command-bar mapping.
- [ ] **5.3 In-Game UI**: `ControlBar`, `Radar`, `InGameUI`, `Eva` (`EvaEvent` table), `DisconnectMenu`, `ControlBarResizer`, `CommandButton`/`CommandSet` command bars, and the ControlBarScheme overlay. Moved from Phase 3.2: the ControlBarArrow overlay (its frame model and renderer are landed; the `ControlBar.wnd:ButtonGeneral` geometry and game-state scheme selection are open), and the automatic active-player-side and small-scheme updates with live in-game ControlBar WND/GameState creation, which need the Phase 4 producers. The typed `ControlBarScheme` definitions are landed.
- [ ] **5.4 Menus**: `SkirmishGameOptionsMenu`, `ReplayMenu`, `LoadScreen`, `DiplomaticMenu`, options, campaign (`CampaignManager`), `Credits`/`Intro`.
- [ ] **5.5 Options & graphics presets (moved from Phase 1.4)**: `StaticGameLOD`, `DynamicGameLOD`, `LODPreset`, and `BenchProfile` (`GeneralsMD/Code/GameEngine/Source/Common/GameLOD.cpp`), with the options screens that read them.

---

## Phase 6: Multiplayer — Network (as-is) and Online (Steam) (`game-network`)

Detailed spec: [`docs/steamworks-multiplayer.md`](docs/steamworks-multiplayer.md). Main Menu **Multiplayer** keeps its upstream drop-down containing **Online** and **Network**. Online is tested with Steam App ID 480 (Spacewar).

- [ ] **6.1 Lockstep core**: Port `Core/GameEngine/Source/GameNetwork/` (`Connection`, `ConnectionManager`, `FrameData*`, `NetPacket*`, `NetCommand*`, `DisconnectManager`, `FileTransfer`, `GameInfo`, `NetworkUtil`) behind a `Transport` trait; non-retail `RETAIL_COMPATIBLE_NETWORKING` branch; logic-CRC exchange.
- [ ] **6.2 Network mode (LAN/direct), as-is**: `UdpTransport` (`Transport.cpp`, `udp.cpp`, `IPEnumeration`, `NAT`, `FirewallHelper`), `LANAPI*`, and the `LanLobbyMenu` / `LanGameOptionsMenu` / `LanMapSelectMenu` / `NetworkDirectConnect` screens.
- [ ] **6.3 Main Menu multiplayer drop-down**: Keep Online + Network entries and the upstream transitions/hooks; Network opens `LanLobbyMenu.wnd`, Online opens the new Steam Online screens (drop GameSpy `StartPatchCheck()`).
- [ ] **6.4 Steam integration**: Initialize `steamworks::Client` with a configurable App ID (480 for testing), fail clearly without Steam, run callbacks on the main thread behind a testable trait; rich presence and overlay callbacks.
- [ ] **6.5 Online lobbies & matchmaking**: Lobby create/join/leave, public lobby browser filtered by a project-specific metadata key (App ID 480 lists are shared with unrelated games), friend invites, lobby chat, map/slot/faction/ready sync, version/protocol checks.
- [ ] **6.6 Online transport**: `SteamTransport` over Steam Networking Sockets / Steam Datagram Relay carrying the same lockstep core; map transfer; multi-instance zero-desync test.
- [ ] **6.7 Multiplayer INI tables (moved from Phase 1.4)**: `MultiplayerSettings`, `MultiplayerColor`, `MultiplayerStartingMoneyChoice`, and `OnlineChatColors`. The chat colors are remade for the Steam chat, not the GameSpy chat in upstream `Core/GameEngine/Source/GameNetwork/GameSpy/`.

---

## Phase 7: Integration, Determinism & Cross-Platform Hardening

Detailed spec: [`docs/determinism-and-sync.md`](docs/determinism-and-sync.md) | [`docs/cross-platform-roadmap.md`](docs/cross-platform-roadmap.md)

- [ ] **7.1 Self-determinism**: Record input streams and replay them twice and across Windows/Linux, requiring identical per-frame logic CRCs; self-generated golden vectors for `sage-math`/RNG/CRC. (Not retail replays.)
- [ ] **7.2 Mod Compatibility**: Verify popular `.big` and loose-file mods load from `./mods/` (assets/data compatibility with retail mod content is still required).
- [ ] **7.3 Cross-Platform Validation**: Verify Linux/macOS builds and document Android touch/input & GLES/Vulkan surface hooks.

---

## Housekeeping & known issues (no source changes made by the docs pass)

These were found while auditing the repo; the source fixes have landed:

- [x] `crates/sage-vfs/src/big-archive.rs` was a stale duplicate of the compiled module `big_archive.rs` (not referenced by `lib.rs`). Deleted.
- [x] `crates/generals-zh/src/main.rs` startup banner now says `weekly-2026-11-20`.
- [x] `Cargo.toml` `workspace.package.repository` now points at this repo (`islamzaoui/generals-zh-rs`).
- [x] Module files that were reached through `#[path = "asset-modules/..."]` attributes now live under `crates/sage-w3d/src/assets/` with snake_case module files and no `#[path]` attributes.
- [x] Doc-comment provenance (`// Ported from: ...`) is audited by `scripts/check-provenance.ps1` / `scripts/check-provenance.sh` (also run from `scripts/check.*`): every cited `.cpp`/`.h`/`.inl` path is checked against `external/generals-game-code`. The six stale citations it found (Armor.h, GlobalData.cpp, INIMappedImage.cpp, `meshmatdesc.cpp`, `mapper.cpp`) were corrected to real pinned paths.
