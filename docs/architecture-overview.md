# Architecture Overview & C++ to Rust Mapping

This document maps [`TheSuperHackers/GeneralsGameCode`](https://github.com/TheSuperHackers/GeneralsGameCode/tree/weekly-2026-11-27) (`weekly-2026-11-27`, commit `a54a976724b7d794ce348160396f55fc38a861a5`) to the `generals-zh-rs` workspace crates.

## 1. Crate Dependency Graph

```
                  +---------------+
                  |  generals-zh  |  (binary: CLI, asset locator, main loop)
                  +-------+-------+
                          |
       +------------------+------------------+
       |                  |                  |
+------v------+    +------v------+    +------v-------+
| game-client |    | game-logic  |    | game-network |
+------+------+    +------+------+    +------+-------+
       |                  |                  |
       +--------+---------+--------+---------+
                |                  |
         +------v------+    +------v------+
         |   sage-ui   |    |  sage-audio |
         +------+------+    +------+------+
                |                  |
    +-----------+--------+---------+-----------+
    |           |        |         |           |
+---v----+ +----v---+ +--v-----+ +-v--------+ +v---------+
|sage-w3d| |sage-ini| |sage-vfs| |sage-video| |sage-render|
+---+----+ +----+---+ +--+-----+ +-+--------+ +----+-----+
    |           |        |         |               |
    +-----------+--------+---------+---------------+
                         |
                 +-------v-------+
                 | sage-platform |
                 +-------+-------+
                         |
             +-----------+-----------+
             |                       |
      +------v------+         +------v------+
      |  sage-core  |         |  sage-math  |
      +-------------+         +-------------+
```

## 2. C++ Source Directory to Rust Crate Mapping

| C++ Directory (`external/generals-game-code/`) | Rust Crate | Responsibility |
| --- | --- | --- |
| `Core/Libraries/Source/WWVegas/WWMath/` | `crates/sage-math` | WWMath vector extensions, 3x3/3x4 matrices, quaternion, bounding volumes, scalar helpers and fast trig tables (GameMath golden parity pending) |
| `Core/Libraries/Source/WWVegas/WWLib/`, `Core/GameEngine/Source/Common/System/` | `crates/sage-core` | Windows-1252/UTF-16 strings, CRC32, six-word RNG streams, `NameKeyGenerator`, `BitFlags`, subsystem lifecycle manager |
| `Core/GameEngine/Source/Common/System/ArchiveFile*`, `Win32BIGFile*` | `crates/sage-vfs` | `.big` archive reader, Gen + ZH asset discovery, `./mods/` mounting |
| `Core/GameEngine/Source/Common/INI/` | `crates/sage-ini` | INI lexer/parser, `#include`/`#define`, `FieldParse` descriptors |
| `Core/Libraries/Source/WWVegas/WW3D2/` (W3D loaders) | `crates/sage-w3d` | `.w3d` chunk parser (meshes, skeletons, animations, HLOD, emitters) |
| `Core/Libraries/Source/WWVegas/WW3D2/`, `GeneralsMD/Code/GameEngineDevice/Source/W3DDevice/` | `crates/sage-render` | `wgpu` rendering backend replacing DirectX 8 / WW3D2 |
| `Core/Libraries/Source/WWVegas/WWAudio/`, `GeneralsMD/Code/GameEngineDevice/Source/MilesAudioDevice/` | `crates/sage-audio` | Audio engine replacing Miles Sound System via `kira` |
| `GeneralsMD/Code/GameEngineDevice/Source/VideoDevice/` | `crates/sage-video` | Video playback abstraction replacing Bink Video |
| `GeneralsMD/Code/Main/WinMain.cpp`, `Core/GameEngineDevice/Source/Win32Device/` | `crates/sage-platform` | `winit` windowing, input, OS paths, clipboard |
| `GeneralsMD/Code/GameEngine/Source/GameClient/GUI/`, `Language/` | `crates/sage-ui` | `.wnd` layout parser, `GameWindow`, gadgets, `.csf` localization |
| `GeneralsMD/Code/GameEngine/Source/GameLogic/` | `crates/game-logic` | Deterministic 30Hz simulation, objects, modules, AI, pathfinding, scripts |
| `GeneralsMD/Code/GameEngine/Source/GameClient/` | `crates/game-client` | Drawables, particles, FX, tactical camera, HUD, menu callbacks |
| `GeneralsMD/Code/GameEngine/Source/GameNetwork/` | `crates/game-network` | Lockstep frames, CRC sync, Steamworks lobbies & P2P transport |
| `GeneralsMD/Code/Main/`, `GameMain.cpp` | `crates/generals-zh` | Standalone binary entry point |
