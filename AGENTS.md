# Agent & Contributor Guidance (`AGENTS.md`)

This document defines mandatory rules for AI agents and human contributors working on `generals-zh-rs`.

## 1. Upstream Reference & Scope Freeze

- **Upstream Source**: `external/generals-game-code` (`https://github.com/TheSuperHackers/GeneralsGameCode`).
- **Pinned Revision**: Tag `weekly-2026-11-27`, commit **`a54a976724b7d794ce348160396f55fc38a861a5`**.
- **Strict Cutoff**: Do **not** port or incorporate commits made after `a54a976724b7d794ce348160396f55fc38a861a5`. Always inspect C++ sources inside `external/generals-game-code/` at that exact commit.
- **Target Game**: `GeneralsMD` (Zero Hour) and shared `Core/` libraries.

## 2. Porting Order (Engine First, Game Second)

1. **SAGE Engine (`crates/sage-*`)**: Port the minimum viable engine subsystems needed to boot, mount `.big` archives, parse `.ini`/`.csf`/`.wnd`/`.w3d`, open a window, render, and play audio.
2. **Game Logic & Client (`crates/game-logic`, `crates/game-client`)**: Port deterministic simulation, `ThingTemplate` / `Object` / `Module` systems, AI, pathfinding, scripting, UI callbacks, and drawables.
3. **Multiplayer (`crates/game-network`)**: Port lockstep frame synchronization and replace GameSpy/LAN with **Steamworks SDK** lobbies and P2P networking.

## 3. Repository & Naming Conventions

- **All custom directory and file names must be `kebab-case`** (e.g., `sage-vfs`, `big-archive.rs`, `steamworks-multiplayer.md`).
  - Standard Rust/Git filenames (`Cargo.toml`, `README.md`, `AGENTS.md`, `plan.md`, `src/lib.rs`, `src/main.rs`) remain as required by Cargo/Git.
- **No `unsafe` in game logic**: Keep `game-logic` and `game-client` 100% safe Rust. Restrict FFI/`unsafe` to `sage-platform`, `sage-render`, `sage-audio`, and `game-network` (Steamworks bindings) if strictly necessary.
- **No OS-specific APIs in game crates**: Never call `winapi`/`windows-sys` directly from `game-logic`, `game-client`, or `sage-ui`. Route platform calls through `sage-platform`.

## 4. 1:1 Porting & Determinism Rules

- **Preserve Simulation Determinism**: `game-logic` MUST remain bit-for-bit deterministic across runs and platforms.
  - Use `sage-math` (`libm`-backed deterministic trig/sqrt/pow matching `GameMath`/`fdlibm` in `TheSuperHackers/GeneralsGameCode`) for all gameplay math.
  - Never use `HashMap`/`HashSet` with randomized `RandomState` iteration order inside simulation state; use `BTreeMap` or deterministic index-backed arenas.
  - Keep `LogicFrame` fixed-timestep updates strictly decoupled from variable render framerate (`sage-render`).
- **Document C++ Provenance**: Every ported module should include a doc comment citing the corresponding C++ path in `external/generals-game-code` (e.g., `// Ported from: Core/GameEngine/Source/Common/INI/INI.cpp`).

## 5. Assets, Standalone Execution & `/mods`

- Never embed or commit EA game assets.
- `sage-vfs` must locate both **Generals** (base) and **Zero Hour** (`GeneralsMD`) install directories (via registry/Steam library paths on Windows, CLI flags, or config file) and layer archives in exact Zero Hour precedence.
- Mods must be discovered and mounted from `./mods/` (never the root directory).

## 6. Online & Network Multiplayer Rules

- Keep the **Online** tab/screen. Implement it as the Steamworks internet multiplayer experience (Steam lobbies, friend invites, lobby browser, and Steam P2P transport).
- The Main Menu **Multiplayer** button opens **Online**, not Network.
- Keep the separate **Network** screen and its existing local/direct networking behavior unchanged. Do not merge it with Online or redirect its traffic through Steam as part of the Online work.
- Keep Steam callbacks and transport events outside deterministic game-logic state.

## 7. Workflow & Verification

- Before starting any task, read [`plan.md`](plan.md) and the linked design doc in [`docs/`](docs/).
- Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets`, and `cargo test --workspace` after every change.
- Update the checklist in [`plan.md`](plan.md) as steps are completed.
