# Determinism, Math & Replay Consistency

This project is an enhanced build and is **not retail compatible** (see [`AGENTS.md`](../AGENTS.md) §0). The determinism goal is therefore:

> Two builds of this project at the same version, on any supported OS/CPU, given the same initial state and the same ordered command stream, produce bit-identical simulation state on every logic frame.

Bit-parity with retail 1.04 binaries (MSVC/x87 floating point, retail `GameMath`/fdlibm behavior) is **not** a goal, and no retail replay or lobby compatibility is promised. Upstream's `RETAIL_COMPATIBLE_*` branches are not ported (take the non-retail branch).

Reference:
- `external/generals-game-code/cmake/gamemath.cmake` (upstream's deterministic math comes from the external `TheSuperHackers/GameMath` dependency, `USE_DETERMINISTIC_MATH`)
- `Core/Libraries/Source/WWVegas/WWMath/`
- `GameLogic.cpp` CRC generation (`getCRC`, `MSG_LOGIC_CRC`)

## Rules for Bit-Exact Simulation

1. **Floating-point transcendentals**: gameplay code must not call platform `f32::sin`/`cos`/`sqrt`/`atan2`/`powf` directly. `sage-math` routes them through the Rust `libm` software implementation (identical on every platform) and provides generated WWMath-style fast lookup tables. Because retail parity is not required, `libm` results do not have to match upstream `GameMath`; they only have to be self-consistent across Rust builds.
2. **No `HashMap` iteration in logic**: `std::collections::HashMap` uses randomized hashing. Use `BTreeMap` or dense `Vec`/arena IDs in `game-logic`.
3. **Strict `LogicFrame` isolation**: rendering interpolation, camera movement, audio playback, and Steam/network callbacks never mutate `GameLogic` state or consume the logic RNG. Network events are queued and applied at frame boundaries through the command list.
4. **Operation order**: preserve the original scalar expression order in vector, matrix, interpolation, and RNG calculations. No reassociation and no fused multiply-add in simulation code (watch compiler flags and `f32::mul_add`).
5. **Random streams**: audio, client presentation, and logic use separate six-word streams. Only the logic stream participates in gameplay and the logic CRC.
6. **Update order**: port `GameLogic::update()` ordering and the sleepy-update heap exactly (see [`game-logic-porting.md`](game-logic-porting.md)).
7. **CRC checksums**: port `GameLogic::getCRC()` / `Object::crc()` (via the `Xfer` CRC path) so lockstep multiplayer and replay verification detect any divergence immediately. The CRC value only needs to agree between Rust builds.

## Validation Strategy (Phase 7)

- **Self-replay determinism**: record an input stream, simulate it twice (and on Windows and Linux CI machines or developer machines), and require identical per-frame logic CRCs.
- **Golden vectors**: generate vectors for `sage-math`/RNG/CRC from the Rust implementation itself and check them into tests as regression guards across platforms. Comparing against C++ `GameMath` is optional, informational, and never a gate.
- **Network desync**: the lockstep CRC exchange (`NetCRC`) must report zero mismatches in a multi-instance test over both Network and Online transports.
