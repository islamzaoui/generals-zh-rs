# Determinism, Math Parity & Replay Compatibility

Reference:
- [`TheSuperHackers/GeneralsGameCode` Discussion #369](https://github.com/TheSuperHackers/GeneralsGameCode/discussions/369) (Security & Mismatch Mechanism)
- `Core/Libraries/Source/WWVegas/WWMath/` & `GameMath` (`fdlibm`)

## Rules for Bit-Exact Simulation

The Phase 1.1/1.2 implementation provides the deterministic API surface and retail RNG state machine. Cross-language bit-exactness remains a validation gate, not an assumed property.

1. **Floating-Point Transcendentals**: Gameplay code must not call platform `f32::sin`/`cos`/`sqrt`/`atan2` directly. `sage-math` routes these operations through the Rust `libm` software implementation and provides generated WWMath-style fast lookup tables. The pinned game source uses the separate `GameMath` C library; identical API semantics do not by themselves prove bit-identical results. Do not claim retail replay parity until Phase 7 golden vectors compare the Rust and reference implementations on the supported Windows toolchain.
2. **No `HashMap` Iteration in Logic**: `std::collections::HashMap` uses randomized hashing (`RandomState`). Use `BTreeMap` or dense `Vec`/arena IDs in `game-logic`.
3. **Strict `LogicFrame` Isolation**: Rendering interpolation, camera movement, audio playback, and Steam overlay callbacks must never mutate `GameLogic` state or consume `GameRandom`.
4. **Operation Order**: Preserve the original scalar expression order in vector, matrix, interpolation, and RNG calculations. Do not introduce reassociation or fused multiply-add into deterministic simulation code without updating the compatibility vectors.
5. **Random Streams**: Audio, client presentation, and logic use separate six-word streams. Only the logic stream participates in gameplay/replay CRC; drawing or audio code must never advance it.
6. **CRC Checksums**: Port `GameLogic::getCRC()` and `Object::crc()` so multiplayer lockstep and `.rep` replay verification detect any divergence immediately.
