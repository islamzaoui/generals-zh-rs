# SAGE Engine Porting Guide (Phases 1–3)

This guide covers porting the minimum viable **SAGE** engine from `external/generals-game-code/Core/` and `GeneralsMD/Code/GameEngineDevice/` before game logic/client.

## 1. Subsystem Initialization Order

Mirror `GameEngine::init()` (`GeneralsMD/Code/GameEngine/Source/Common/GameEngine.cpp`):
1. `sage-core`: Initialize logging, `NameKeyGenerator`, `CRC32` tables, `GameRandom`.
2. `sage-platform`: Create `winit` window and OS filesystem context.
3. `sage-vfs`: Discover Generals + Zero Hour directories, mount `.big` archives and `./mods/`.
4. `sage-ui` (Text): Load `generals.csf` string table from VFS.
5. `sage-ini`: Parse `Data/INI/GameData.ini`, `Water.ini`, `Weather.ini`, `CommandMap.ini`.
6. `sage-render`: Initialize `wgpu` surface, swapchain, default pipelines, and font atlas.
7. `sage-audio`: Initialize `kira` audio manager and load `GameAudio.ini`.
8. `sage-video`: Initialize video player for `EA_logo.bik` / `sizzle.bik` (or graceful skip).

## 2. WWVegas (`WWMath`, `WWLib`, `WW3D2`) Porting Notes

- **C++ Inheritance -> Rust Composition/Traits**: WW3D2 uses deep `RenderObjClass` / `RefCountClass` hierarchies. In Rust, model `RenderObj` as an enum or trait object (`Mesh`, `HLod`, `Box`, `ParticleEmitter`, `NullObj`) stored in typed arenas (`SlotMap` / `Vec` generational indices) instead of `RefCountClass` raw pointers.
- **Coordinate System**: SAGE uses a right-handed Z-up coordinate system for world logic (`X` east, `Y` north, `Z` up) and converts to W3D/render space cleanly in `sage-render`. Keep this exact convention so `.map` and `.w3d` coordinates match 1:1.

## 3. Rendering (`sage-render` via `wgpu`)

DirectX 8 fixed-function + vertex/pixel shaders in `WW3D2` map to `wgpu` pipelines:
- **Terrain**: Heightmap mesh chunks with multi-pass texture blending (`WorldHeightMap` blend tiles) and dynamic cliff/water shaders.
- **W3D Models**: Rigid meshes and skinned hierarchies (`HIERARCHY` + `ANIMATION` chunks) with house-color tinting (`HouseColor` mask).
- **2D UI**: Batched textured quads in screen coordinates for `.wnd` windows, `MappedImage`s, and bitmap/TTF text.
