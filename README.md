# Generals: Zero Hour — Rust Port (`generals-zh-rs`)

A 1:1 Rust port of **Command & Conquer: Generals – Zero Hour**, based on the [TheSuperHackers/GeneralsGameCode](https://github.com/TheSuperHackers/GeneralsGameCode/tree/weekly-2026-11-20) community code at tag `weekly-2026-11-20` (commit `1f876ba4bf6e582a6d50e37b6ebc715f2a573137`).

It is an **enhanced standalone game, not a retail-compatible build**: it does not load retail saves or replays and does not join retail lobbies.

## Core Goals

1. **1:1 Behavioral Parity with Upstream**: Port the SAGE engine first, then `GeneralsMD` game logic and client, matching `weekly-2026-11-20` (nothing after commit `1f876ba4bf6e582a6d50e37b6ebc715f2a573137`). Where upstream has `RETAIL_COMPATIBLE_*` switches, the non-retail behavior is ported.
2. **Standalone Executable (No EA Assets Shipped)**: The game requires a legal **Generals** and **Zero Hour** install and imports their assets (`.big` archives, maps, INI, W3D, audio, video) at runtime.
3. **Multiplayer = Network + Online**: The Main Menu **Multiplayer** button opens a drop-down with **Network** (upstream LAN/direct play, ported as-is) and **Online** (remade on the Steam network: lobbies, friend invites, Steam Networking Sockets). Online is tested with Steam App ID 480 (Spacewar).
4. **`/mods` Directory Modding**: Standard `.big` and loose-file override semantics, loaded from `./mods/` instead of the game root.
5. **Windows 10/11 Primary, Cross-Platform Ready**: Targets `x86_64-pc-windows-msvc` first while isolating OS/graphics/audio behind `sage-platform`, `sage-render`, and `sage-audio` for later Linux, macOS, and Android support.

## Quickstart

1. Initialize the C++ reference submodule at the pinned commit:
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
   The same paths can be stored in the platform config file under `[paths]`; see [`docs/assets-and-modding.md`](docs/assets-and-modding.md).
4. See [`plan.md`](plan.md) for the phased porting checklist and [`AGENTS.md`](AGENTS.md) for contributor/agent conventions.

## Developer check script

`./scripts/check.ps1` (Windows) or `./scripts/check.sh` (Linux/macOS) runs `cargo fmt`, the file-length lint, `cargo clippy -D warnings`, `cargo test`, then `cargo build` (add `-Release` / `--release` for a release build). It is for human developers; agents and CI do not use it. Every script in `scripts/` has a `.ps1` and a `.sh` version.

## CI

GitHub Actions runs the file-length lint (`scripts/check-file-length.sh`, max 500 lines per `.rs` file), `cargo clippy`, and `cargo test` over this repo's own crates and uploads only the issues as a single unzipped text artifact, `ci-issues.txt`. It exists so agents without a Rust toolchain can read lint/test errors.

## Legal Notice

This repository contains **no copyrighted Electronic Arts assets**. You must own a legal copy of *Command & Conquer: Generals* and *Command & Conquer: Generals – Zero Hour* to supply the required game data files.
