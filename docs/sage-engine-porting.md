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

The initial render path now creates a surface/device/depth target and submits indexed scene meshes. The renderer exposes camera and model transforms, a 128-entry single-bone palette, a base texture and a four-layer splat texture set. CPU asset support includes TGA grayscale/true-color (including RLE), DDS BC1/BC2/BC3 and masked 32-bit images, heightmap terrain generation, wave-updated water grids, projected planar shadows, road/bridge ribbons, and screen-space sprite batches.

Remaining WW3D2 work is substantial: decode all material/shader/pass state and texture stages, evaluate full hierarchy animation poses, apply house-color masks and retail lighting/material semantics, add specialized terrain/water/shadow/UI pipelines, and connect the render submission to the game client's drawable and UI layers. The current implementation is a renderer foundation, not a 1:1 DirectX 8 renderer replacement.


## 4. Phase 1 math and core runtime implementation

The Phase 1 foundation crates now expose the following compatibility layers:

- `sage-math`: glam-backed `Vector2/3/4` storage with WWMath extension traits; `Matrix3x3`, true 3x4 affine `Matrix3D`, `Quaternion`, and 4x4 `Mat4` storage; Plane classification and intersection; center/extent `AABox`; `OBBox` SAT intersection; sphere construction, union, and transforms; scalar `WWMath` helpers and lazily initialized fast trig tables.
- `sage-core`: incremental IEEE CRC32; `AsciiString` with explicit Windows-1252 storage; `UnicodeString` with UTF-16 code-unit semantics; three independent six-word RNG streams; fixed-width `BitFlags`; retail-order `NameKeyGenerator`; and a subsystem manager that enforces initialization/update/reset/shutdown ordering.

### Compatibility boundaries

- The original `AsciiString` uses the active Windows ANSI code page. The Rust port fixes this to Windows-1252 so the same bytes are produced independent of the host OS; a future game-data locale layer can make this policy configurable if other code pages are required.
- The original build links its separate `GameMath` implementation. Rust currently uses the `libm` software routines and generates lookup tables at startup. Function coverage and numerical behavior are ported, but bit-exact parity must be established against reference-generated golden vectors on Windows/MSVC before multiplayer or replay compatibility is asserted.
- `Matrix3D` is stored as three rows by four columns (3x4 affine), not a 4x4 alias. `Mat4` remains available for render-facing 4x4 matrices.
- OBB transforms assume an orthogonal rotation/scale transform; arbitrary shear cannot be represented by an orthogonal box and must be converted to an enclosing AABB.

