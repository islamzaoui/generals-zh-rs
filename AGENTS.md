# Agent & Contributor Guidance (`AGENTS.md`)

This document defines mandatory rules for AI agents and human contributors working on `generals-zh-rs`.

## 0. What This Project Is

`generals-zh-rs` is a **1:1 Rust port of the upstream C++ game code** (`TheSuperHackers/GeneralsGameCode`) with exactly two intentional deviations:

1. **Online multiplayer** is remade on top of the Steam network (Steamworks lobbies + Steam Networking Sockets) instead of GameSpy/WOL.
2. **Asset loading** is standalone: the game is its own executable and imports assets from a user's existing **Generals** and **Zero Hour** installs (see §5).

Everything else (simulation, AI, scripting, UI, rendering behavior, LAN/Network mode) must match the upstream source at the pinned revision. If upstream does something, the port does it the same way, unless a rule below says otherwise. Device-layer replacements sanctioned by §1 are not counted among those two deviations: Miles is replaced by `kira`, Bink by the video adapter (including upstream's FFmpeg backend), DirectX 8 by `wgpu`, and the Win32 platform layer by `winit`.

**This is NOT a retail-compatible build.** It is an *enhanced* version of the original game:

- It does not need to load retail saves, play retail `.rep` replays, or join retail/other-build lobbies. Rust builds only need to interoperate with **other builds of this project** at the same version.
- Wherever upstream gates behavior behind `RETAIL_COMPATIBLE_*` (`CRC`, `XFER_SAVE`, `NETWORKING`, `PATHFINDING`, `PATHFINDING_ALLOCATION`, `AIGROUP`, `CIRCLE_FILL_ALGORITHM`, `DATA`, `GAME`), port the **non-retail branch** (the `#else` / fixed behavior). Do not port the retail-compatibility branch.
- Data compatibility with retail assets (INI, `.map`, `.w3d`, `.csf`, `.wnd`, `.big`, mods) is still required: that is what the game loads.

## 1. Upstream Reference & Scope Freeze

- **Upstream Source**: `external/generals-game-code` (`https://github.com/TheSuperHackers/GeneralsGameCode`).
- **Pinned Revision**: Tag `weekly-2026-11-20`, commit **`1f876ba4bf6e582a6d50e37b6ebc715f2a573137`**.
- **Strict Cutoff**: Do **not** port or incorporate commits made after `1f876ba4bf6e582a6d50e37b6ebc715f2a573137`. Always inspect C++ sources inside `external/generals-game-code/` at that exact commit (run `git -C external/generals-game-code rev-parse HEAD` if unsure).
- **Target Game**: `GeneralsMD` (Zero Hour) and the shared `Core/` libraries. The `Generals/` (base game) code tree is not ported; base Generals only contributes assets.
- **Not ported (replaced)**: GameSpy / WOL / GameSpy-GP code and menus (`GameSpy*`, `WOL*`), the patch/download checks, Miles, Bink, DirectX 8, and the Win32 platform layer. Their roles are filled by Steamworks (Online), `kira`, a video adapter, `wgpu`, and `winit`.

## 2. Porting Order (Engine First, Game Second)

1. **SAGE Engine (`crates/sage-*`)**: Port the engine subsystems needed to boot, mount `.big` archives, parse `.ini`/`.csf`/`.wnd`/`.w3d`/`.map`, open a window, render, and play audio. **Phases 1–3 are engine-only**: they port no Zero Hour (`GeneralsMD/`) code, no Zero Hour screens, and no game-only definitions. Game content is moved to the phase that owns it (see the phase boundary in [`plan.md`](plan.md)).
2. **Game Logic & Client (`crates/game-logic`, `crates/game-client`)**: Port deterministic simulation, `ThingTemplate` / `Object` / `Module` systems, AI, pathfinding, scripting, UI callbacks, and drawables.
3. **Multiplayer (`crates/game-network`)**: Port the upstream lockstep network core and the **Network** (LAN/direct) mode as-is, then add the Steam-based **Online** mode.

Prefer a thin vertical slice as soon as the prerequisites exist rather than finishing every subsystem in isolation first. The first slice is an engine boot (mount, load a `.wnd` layout, render, take input) in Phase 3; the Zero Hour Main Menu slice is Phase 5.0.

## 3. Repository & Naming Conventions

- **All custom directory and file names must be `kebab-case`** (e.g., `sage-vfs`, `steamworks-multiplayer.md`).
  - Exceptions: standard Rust/Git/Cargo filenames (`Cargo.toml`, `README.md`, `AGENTS.md`, `plan.md`, `src/lib.rs`, `src/main.rs`), and **Rust module files**, which must be `snake_case` because the filename is the module identifier (`big_archive.rs`). Do not use `#[path]` attributes just to get kebab-case module files, and never keep two files for the same module.
- **No `unsafe` in game logic**: `game-logic` and `game-client` are 100% safe Rust and must keep `#![forbid(unsafe_code)]` (the workspace-level `unsafe_code = "warn"` is only a default; the `forbid` is the enforcement). Restrict FFI/`unsafe` to `sage-platform`, `sage-render`, `sage-audio`, and `game-network` (Steamworks bindings) and only if strictly necessary.
- **No OS-specific APIs in game crates**: Never call `winapi`/`windows-sys` directly from `game-logic`, `game-client`, or `sage-ui`. Route platform calls through `sage-platform`.
- **Crate dependency direction** follows [`docs/architecture-overview.md`](docs/architecture-overview.md). `game-logic` must not depend on `sage-ui`, `sage-audio`, `sage-render`, `sage-platform`, or `game-client`.

## 4. 1:1 Porting & Determinism Rules

- **Preserve simulation determinism between builds of this project**: `game-logic` MUST be bit-for-bit deterministic across runs, machines, and operating systems, for the same project version. (Bit-parity with the retail MSVC/x87 binaries is explicitly **not** a goal.)
  - Use `sage-math` (`libm`-backed deterministic trig/sqrt/pow) for all gameplay math. Never call platform `f32::sin`/`cos`/`atan2`/`powf` in simulation code.
  - Never use `HashMap`/`HashSet` with randomized `RandomState` iteration order inside simulation state; use `BTreeMap` or deterministic index-backed arenas.
  - Keep `LogicFrame` fixed-timestep updates (30 Hz) strictly decoupled from the variable render framerate.
  - Preserve upstream scalar expression order; no fused multiply-add or reassociation in simulation code.
- **Document C++ provenance**: Every ported module should include a doc comment citing the corresponding C++ path in `external/generals-game-code` (e.g., `// Ported from: Core/GameEngine/Source/Common/INI/INI.cpp`).
- **Cite real paths.** Verify a C++ path exists at the pinned commit before citing it. Do not describe upstream behavior from memory; read the source.

## 5. Assets, Standalone Execution & `/mods`

- Never embed or commit EA game assets.
- The executable is standalone but **requires a legal Generals and a legal Zero Hour install** from which assets are imported at runtime.
- `sage-vfs` locates both **Generals** (base) and **Zero Hour** (`GeneralsMD`) install directories (registry/Steam/EA App paths on Windows, CLI flags, or config file) and layers archives in exact Zero Hour precedence.
- Mods are discovered and mounted from `./mods/` (never the game root).

## 6. Multiplayer: Network & Online

Main Menu flow matches upstream: the **Multiplayer** button opens the Multiplayer drop-down (`MainMenu.cpp`, `DROPDOWN_MULTIPLAYER`), which contains **Online** and **Network** entries. Do not remove either, and do not change what **Multiplayer** itself does.

- **Network** (`MainMenu.wnd:ButtonNetwork` → `LanLobbyMenu.wnd`) is ported **as-is** from upstream: `LANAPI` UDP discovery/lobby, direct connect, and the `Transport` / `ConnectionManager` lockstep stack. No Steam involvement.
- **Online** (`MainMenu.wnd:ButtonOnline`) is **remade** for the Steam network: Steam lobbies, friend invites, lobby browser, and Steam Networking Sockets (relay) transport. It replaces the GameSpy/WOL screens. It must reuse the same lockstep core (`ConnectionManager`, `FrameDataManager`, `NetCommandMsg`, CRC checks) as Network; only the transport and the matchmaking/lobby layer differ.
- **Test App ID**: development and testing use Steam App ID **480 (Spacewar)**. Because every developer shares that App ID's lobby list, all lobby searches must filter on a project-specific metadata key and value. A production App ID is a later decision; keep the App ID configurable.
- Keep Steam callbacks and transport events outside deterministic game-logic state; they may only enqueue validated network events.

## 7. Workflow & Verification

- Before starting any task, read [`plan.md`](plan.md) and the linked design doc in [`docs/`](docs/).
- Run, as far as your environment allows, `scripts/check-file-length.sh` (no Rust source file may exceed **500 lines**), `scripts/check-provenance.sh` (every cited C++ path must exist at the pin), `cargo clippy --workspace --all-targets`, and `cargo test --workspace` after every change. Formatting (`cargo fmt`) is not a required check.
- CI (`.github/workflows/ci.yml`) exists only to produce a **single text artifact** (`ci-issues.txt`, uploaded unzipped) containing only the `file-length`, `clippy`, and `test` issues for this repository's own crates. It is for agents that cannot run Rust locally: download that one file and fix what it lists. CI does not build releases, publish anything, or touch the upstream submodule.
- Update the checklist in [`plan.md`](plan.md) as steps are completed, record implementation details in [`progress.md`](progress.md), and keep docs honest: a feature is checked only when its code and tests exist.
