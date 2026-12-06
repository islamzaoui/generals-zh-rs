# SAGE Engine Porting Guide (Phases 1–3)

This guide covers porting the minimum viable **SAGE** engine from `external/generals-game-code/Core/` (including `Core/GameEngineDevice/`) and only the engine-init file in `GeneralsMD/Code/` (`GameEngine.cpp`, read for init order only; no Zero Hour game code is ported from it) before game logic/client. Upstream reference: tag `weekly-2026-11-20` (`1f876ba4bf6e582a6d50e37b6ebc715f2a573137`).

Scope: Phases 1–3 are engine-only. This guide does not port Zero Hour (`GeneralsMD/`) code, Zero Hour screens, or game-only definitions. Those belong to Phases 4–5 (see the phase boundary in [`plan.md`](../plan.md)).

## 1. Subsystem Initialization Order

Mirror `GameEngine::init()` (`GeneralsMD/Code/GameEngine/Source/Common/GameEngine.cpp`; read it for the authoritative order, the list below is a simplification):
1. `sage-core`: Initialize logging, `NameKeyGenerator`, `CRC32` tables, `GameRandom`.
2. `sage-platform`: Create `winit` window and OS filesystem context.
3. `sage-vfs`: Discover Generals + Zero Hour directories, mount `.big` archives and `./mods/`.
4. `sage-ui` (Text): Load `generals.csf` string table from VFS.
5. `sage-ini`: Parse `Data/INI/GameData.ini`, `Water.ini`, `Weather.ini`, `CommandMap.ini`.
6. `sage-render`: Initialize `wgpu` surface, swapchain, default pipelines, and font atlas.
7. `sage-audio`: Initialize the `kira`-backed audio manager (port of the `MilesAudioManager` semantics in `Core/GameEngineDevice/Source/MilesAudioDevice/`) and load audio INI by directory, as upstream `AudioManager::init` does (`Core/GameEngine/Source/Common/Audio/GameAudio.cpp`): `Data/INI/AudioSettings`, `Data/INI/Default/Music`, `Data/INI/Music`, `Data/INI/Default/SoundEffects`, `Data/INI/SoundEffects`, `Data/INI/Default/Speech`, `Data/INI/Speech`, `Data/INI/Default/Voice`, `Data/INI/Voice`, then `Data/INI/MiscAudio` (there is no `GameAudio.ini` load upstream).
8. `sage-video`: Initialize video player for `EA_logo.bik` / `sizzle.bik` (or graceful skip).

## 2. WWVegas (`WWMath`, `WWLib`, `WW3D2`) Porting Notes

- **C++ Inheritance -> Rust Composition/Traits**: WW3D2 uses deep `RenderObjClass` / `RefCountClass` hierarchies. In Rust, model `RenderObj` as an enum or trait object (`Mesh`, `HLod`, `Box`, `ParticleEmitter`, `NullObj`) stored in typed arenas (`SlotMap` / `Vec` generational indices) instead of `RefCountClass` raw pointers.
- **Coordinate System**: SAGE uses a right-handed Z-up coordinate system for world logic (`X` east, `Y` north, `Z` up) and converts to W3D/render space cleanly in `sage-render`. Keep this exact convention so `.map` and `.w3d` coordinates match 1:1.

## 3. Rendering (`sage-render` via `wgpu`)

The current renderer creates the cross-platform `wgpu` adapter/device/surface, depth target, camera/model/bone/texture bind groups, and scene pipelines. It uploads W3D vertex/index data with per-face UV seams and a bounded 128-entry single-bone palette; evaluates iterative hierarchy transforms and inherited pivot visibility; and preserves the two native WW3D2 texture stages in each of up to four prepared material passes. TGA grayscale/16/24/32-bit (including RLE) and DDS BC1/BC2/BC3/masked 32-bit images are decoded and uploaded. W3D texture-table attributes are applied to GPU samplers: U/V clamp flags select clamp-to-edge versus repeat independently, and NO_LOD/mip-count attributes restrict the available mip range. CPU-generated heightmap terrain, four-layer splatting, dynamic water, projected planar shadows, road/bridge ribbons, and screen-space sprite batches are also supported.

Fixed-function shading follows the pinned WW3D2 shader semantics for depth comparison/write, blend factors, inferred fog modes, alpha test, primary/secondary gradients, detail color/alpha operations, specular power, depth-cue-to-alpha, and the supported vertex-material flags. The W3D DetailColorFunc/DetailAlphaFunc pair is converted into WW3D2 runtime post-detail state; serialized PostDetail* bytes are not consumed by the retail conversion routine. W3D mapper wire IDs are explicitly translated to the separate runtime `TextureMapperClass::MAPPER_ID_*` enum before shader dispatch. The shader evaluates the active linear-offset, screen, classic/environment, scale, grid, rotate, sine, step, zigzag, random, edge, bump-environment, world-space axis, and animated world-space grid mappers for both mapper channels; the obsolete silhouette mapping remains a UV passthrough. Camera-space and world-space mapper inputs use the retained view transform.

The live client prepares W3D meshes and textures once, then submits them to ordered opaque, terrain, shadow, water, and sprite queues in one surface presentation. FX shader metadata is retained for higher-level effect dispatch, but arbitrary FX shader bytecode is not executed by the fixed-function scene shader. The remaining renderer validation boundary is visual parity against a retail asset corpus and GPU smoke testing on Windows, Linux, and macOS; CI currently validates WGSL and runs the renderer/client/executable tests on Windows.


## 4. Phase 1 math and core runtime implementation

The Phase 1 foundation crates now expose the following compatibility layers:

- `sage-math`: glam-backed `Vector2/3/4` storage with WWMath extension traits; `Matrix3x3`, true 3x4 affine `Matrix3D`, `Quaternion`, and 4x4 `Mat4` storage; Plane classification and intersection; center/extent `AABox`; `OBBox` SAT intersection; sphere construction, union, and transforms; scalar `WWMath` helpers and lazily initialized fast trig tables.
- `sage-core`: incremental IEEE CRC32; `AsciiString` with explicit Windows-1252 storage; `UnicodeString` with UTF-16 code-unit semantics; three independent six-word RNG streams; fixed-width `BitFlags`; retail-order `NameKeyGenerator`; and a subsystem manager that enforces initialization/update/reset/shutdown ordering.

### Compatibility boundaries

- The original `AsciiString` uses the active Windows ANSI code page. The Rust port fixes this to Windows-1252 so the same bytes are produced independent of the host OS; a future game-data locale layer can make this policy configurable if other code pages are required.
- The original build links the external `TheSuperHackers/GameMath` library (see `cmake/gamemath.cmake`). Rust uses the `libm` software routines and generates lookup tables at startup. Function coverage is ported, but results are not required to match `GameMath` bit-for-bit: this project is not retail compatible, and only self-consistency across Rust builds matters (see [`determinism-and-sync.md`](determinism-and-sync.md)).
- `Matrix3D` is stored as three rows by four columns (3x4 affine), not a 4x4 alias. `Mat4` remains available for render-facing 4x4 matrices.
- OBB transforms assume an orthogonal rotation/scale transform; arbitrary shear cannot be represented by an orthogonal box and must be converted to an enclosing AABB.

