# Determinism, Math Parity & Replay Compatibility

Reference:
- [`TheSuperHackers/GeneralsGameCode` Discussion #369](https://github.com/TheSuperHackers/GeneralsGameCode/discussions/369) (Security & Mismatch Mechanism)
- `Core/Libraries/Source/WWVegas/WWMath/` & `GameMath` (`fdlibm`)

## Rules for Bit-Exact Simulation

1. **Floating-Point Transcendentals**: Standard `f32::sin`/`cos`/`sqrt`/`atan2` in `std` can vary across OS/CPU/MSVC vs glibc. `sage-math` wraps `libm` (pure-Rust `fdlibm` port) for all gameplay-affecting math.
2. **No `HashMap` Iteration in Logic**: `std::collections::HashMap` uses randomized hashing (`RandomState`). Use `BTreeMap` or dense `Vec`/arena IDs in `game-logic`.
3. **Strict `LogicFrame` Isolation**: Rendering interpolation, camera movement, audio playback, and Steam overlay callbacks must never mutate `GameLogic` state or consume `GameRandom`.
4. **CRC Checksums**: Port `GameLogic::getCRC()` and `Object::crc()` so multiplayer lockstep and `.rep` replay verification detect any divergence immediately.
