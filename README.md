# Generals: Zero Hour — Rust Port (`generals-zh-rs`)

A 1:1 clean-architecture Rust port of **Command & Conquer: Generals – Zero Hour** based on the [TheSuperHackers/GeneralsGameCode](https://github.com/TheSuperHackers/GeneralsGameCode/tree/weekly-2026-11-27) community release (`weekly-2026-11-27`, commit `a54a976724b7d794ce348160396f55fc38a861a5`).

## Core Goals

1. **1:1 Behavioral Parity**: Port the SAGE engine first, then `GeneralsMD` game logic and client, matching `weekly-2026-11-27` (excluding commits after `a54a976724b7d794ce348160396f55fc38a861a5`).
2. **Standalone Executable (No EA Assets Shipped)**: Imports base **Generals** and **Zero Hour** assets (`.big` archives, maps, INI, W3D, audio, video) from a user's existing legal installation—just like retail Zero Hour layers over Generals.
3. **Separate Online and Network modes**: The **Online** tab is the Steamworks internet multiplayer experience (Steam Lobbies, friend invites, lobby browser, and Steam P2P/NetworkingSockets). The Main Menu **Multiplayer** button opens **Online**. The separate **Network** tab remains intact with its existing local/direct networking behavior.
4. **`/mods` Directory Modding**: Preserves standard `.big` and loose-file override semantics, loading mods from `./mods/` instead of the game root.
5. **Windows 10/11 Primary, Cross-Platform Ready**: Targets `x86_64-pc-windows-msvc` first while isolating OS/graphics/audio behind `sage-platform`, `sage-render`, and `sage-audio` for future Linux, macOS, and Android support.

## Quickstart

1. Initialize the C++ reference submodule at the pinned `weekly-2026-11-27` commit:
   - Windows (PowerShell): `./scripts/init-submodule.ps1`
   - Linux/macOS: `./scripts/init-submodule.sh`
2. Build and run unit tests:
   ```bash
   cargo check --workspace
   cargo test --workspace
   ```
3. Launch with your existing game installations (the executable validates and mounts both asset sets before continuing):
   ```powershell
   cargo run -p generals-zh -- --generals-dir "C:\Games\Generals" --zh-dir "C:\Games\Zero Hour"
   ```
   The same paths can be stored in the platform config file under `[paths]`; see [`docs/assets-and-modding.md`](docs/assets-and-modding.md) for Steam/EA discovery, `./mods`, and the Documents Maps override.
4. See [`plan.md`](plan.md) for the phased porting checklist and [`AGENTS.md`](AGENTS.md) for contributor/agent conventions.

## Legal Notice

This repository contains **no copyrighted Electronic Arts assets**. You must own a legal copy of *Command & Conquer: Generals* and *Command & Conquer: Generals – Zero Hour* to supply the required game data files.
