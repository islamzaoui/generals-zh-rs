# Architecture Overview & C++ to Rust Mapping

This document maps [`TheSuperHackers/GeneralsGameCode`](https://github.com/TheSuperHackers/GeneralsGameCode/tree/weekly-2026-11-20) at tag `weekly-2026-11-20` (commit `1f876ba4bf6e582a6d50e37b6ebc715f2a573137`) to the `generals-zh-rs` workspace crates.

Project stance (see [`AGENTS.md`](../AGENTS.md) §0): a 1:1 port of upstream except (a) Online multiplayer, which is remade on the Steam network, and (b) standalone asset loading from existing Generals + Zero Hour installs. It is an enhanced build, not retail-compatible.

Upstream splits shared engine code between `Core/` and `GeneralsMD/Code/`; most of `GameLogic`, `GameClient`, `GameNetwork`, and `Common` exist in **both** trees. A Rust module ports the union of the two for its area, so always look in both.

## 1. Crate Dependency Graph

Arrows point from dependent to dependency (`A -> B` means A uses B). This matches the workspace `Cargo.toml` manifests; keep it in sync when adding dependencies.

```
generals-zh (binary: CLI, asset locator, main loop)
  -> game-client, game-logic, game-network, sage-platform, sage-video (and the sage-* crates below)

game-client  -> game-logic, sage-ui, sage-audio, sage-render, sage-w3d, sage-vfs, sage-math, sage-core, winit
game-network -> game-logic, sage-core, steamworks
game-logic   -> sage-ini, sage-vfs, sage-math, sage-core        (NO ui/audio/render/platform/client)

sage-ui      -> sage-vfs, sage-math, sage-core
sage-render  -> sage-w3d, sage-math, wgpu, winit
sage-audio   -> sage-vfs, kira
sage-video   -> sage-vfs
sage-platform-> sage-ui, ab_glyph, winit
sage-ini     -> sage-vfs, sage-core
sage-w3d     -> sage-math
sage-vfs     -> sage-core
sage-core, sage-math: leaf crates
```

`game-logic` is the deterministic core. It must never depend on anything that could introduce frame-rate, audio, rendering, or OS nondeterminism.

## 2. C++ Source Directory to Rust Crate Mapping

Paths are relative to `external/generals-game-code/`.

| C++ Directory | Rust Crate | Responsibility |
| --- | --- | --- |
| `Core/Libraries/Source/WWVegas/WWMath/`; deterministic math from the external `TheSuperHackers/GameMath` dependency (`cmake/gamemath.cmake`) | `crates/sage-math` | WWMath vectors/matrices/quaternion/bounding volumes, scalar helpers, fast trig tables, `libm`-backed deterministic transcendentals |
| `Core/Libraries/Source/WWVegas/WWLib/`, `Core/GameEngine/Source/Common/` (`System/AsciiString.cpp`, `System/UnicodeString.cpp`, `crc.cpp`, `RandomValue.cpp`), `GeneralsMD/Code/GameEngine/Source/Common/` (`NameKeyGenerator.cpp`, `BitFlags.cpp`) | `crates/sage-core` | Windows-1252/UTF-16 strings, CRC32, six-word RNG streams, `NameKeyGenerator`, `BitFlags`, subsystem lifecycle manager |
| `Core/GameEngine/Source/Common/System/` (`ArchiveFile*.cpp`, `BIGFileSystem.cpp`, `LocalFileSystem.cpp`), `GeneralsMD/Code/GameEngine/Source/Common/System/registry.cpp` | `crates/sage-vfs` | `.big` archive reader, Generals + Zero Hour discovery, `./mods/` mounting |
| `Core/GameEngine/Source/Common/INI/` and `GeneralsMD/Code/GameEngine/Source/Common/INI/` | `crates/sage-ini` | INI lexer/parser, `#include`/`#define`, `FieldParse` descriptors, typed block loaders |
| `Core/Libraries/Source/WWVegas/WW3D2/` (W3D file loaders) | `crates/sage-w3d` | `.w3d` chunk parser (meshes, skeletons, animations, HLOD, emitters) |
| `Core/Libraries/Source/WWVegas/WW3D2/`, `Core/GameEngineDevice/Source/W3DDevice/`, `GeneralsMD/Code/GameEngineDevice/Source/W3DDevice/` | `crates/sage-render` | `wgpu` rendering backend replacing Direct3D 8 / WW3D2 |
| `Core/GameEngineDevice/Source/MilesAudioDevice/`, `Core/GameEngine/Source/Common/Audio/` | `crates/sage-audio` | Audio manager replacing the Miles Sound System, built on `kira` (the `WWAudio` library is not used by the Zero Hour audio path) |
| `Core/GameEngineDevice/Source/VideoDevice/`, `Core/GameEngine/Source/GameClient/VideoPlayer.cpp`, `VideoStream.cpp` | `crates/sage-video` | Video playback abstraction replacing Bink |
| `Core/GameEngineDevice/Source/Win32Device/`, `StdDevice/`, `GeneralsMD/Code/Main/WinMain.cpp` | `crates/sage-platform` | `winit` windowing, input, OS paths, cursors |
| `Core/GameEngine/Source/GameClient/` (`GameText.cpp`, `GUI/`, `GlobalLanguage.cpp`, `DisplayString*.cpp`) and `GeneralsMD/Code/GameEngine/Source/GameClient/GUI/` | `crates/sage-ui` | `.wnd` layout parser, `GameWindow`, gadgets, fonts, `.csf` localization |
| `Core/GameEngine/Source/GameLogic/`, `GeneralsMD/Code/GameEngine/Source/GameLogic/`, plus `Common/System/Xfer*.cpp`, `Snapshot.cpp`, `Common/Dict.cpp`, `Common/Thing/`, `Common/RTS/` | `crates/game-logic` | Deterministic 30 Hz simulation, objects, modules, AI, pathfinding, scripts, save/load (Xfer), map loading |
| `Core/GameEngine/Source/GameClient/` (remaining), `GeneralsMD/Code/GameEngine/Source/GameClient/` | `crates/game-client` | Drawables, particles, FX, tactical camera, HUD, input translators, menu callbacks |
| `Core/GameEngine/Source/GameNetwork/` (`Connection`, `ConnectionManager`, `FrameData*`, `NetPacket`, `Transport`, `LANAPI*`, `NAT`, `IPEnumeration`, ...), `GeneralsMD/Code/GameEngine/Source/GameNetwork/` and the `LanLobbyMenu` / `NetworkDirectConnect` / `LanGameOptionsMenu` UI callbacks | `crates/game-network` | Lockstep core + Network (LAN/direct) mode ported as-is; Steam-based Online mode (replaces `GameSpy*`, `WOL*`) |
| `GeneralsMD/Code/Main/WinMain.cpp`, `GeneralsMD/Code/GameEngine/Source/Common/GameMain.cpp`, `GameEngine.cpp`, `Core/GameEngine/Source/Common/CommandLine.cpp` | `crates/generals-zh` | Standalone binary entry point and engine bootstrap |

Not ported (replaced or dropped): `GameSpy*`/`WOL*` online code, `WWDownload`, patch/auto-update, Miles/Bink/DirectX bindings, Win32-only tooling, the `Generals/` base-game source tree.
