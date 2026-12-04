# Standalone Assets & `/mods` Loading Specification

## 1. Standalone Asset Discovery (No Shipped EA Assets)

Zero Hour is an expansion to Command & Conquer: Generals. `generals-zh` ships **zero** EA assets and discovers both installations at startup:
1. **CLI Overrides**: `--generals-dir <path>` and `--zh-dir <path>`.
2. **Config File**: `generals-zh.toml` in the user config directory.
3. **Windows Auto-Detection**:
   - Steam library folders (`AppId` / `libraryfolders.vdf` for *C&C Generals* and *C&C Generals - Zero Hour*).
   - Windows Registry keys (`HKLM\SOFTWARE\WOW6432Node\Electronic Arts\EA Games\Generals` and `Command and Conquer Generals Zero Hour`).
4. **Validation**: Verify required base archives (e.g. `Textures.big`, `Terrain.big`, `W3D.big`, `Audio.big`) and Zero Hour archives (`TexturesZH.big`, `W3DZH.big`, `INIZH.big`, `PatchZH.big`, etc.) exist before booting.

## 2. Virtual File System Mount Precedence (Highest -> Lowest)

1. **Mod Loose Files**: `./mods/<active-mod>/` or loose files in `./mods/`
2. **Mod `.big` Archives**: `./mods/*.big` (sorted lexicographically; replacing the legacy root-folder mod scan)
3. **Zero Hour Loose Overrides** (user maps in `Documents/Command and Conquer Generals Zero Hour Data/Maps/`)
4. **Zero Hour `.big` Archives** (from ZH install dir: `PatchZH.big`, `*ZH.big`)
5. **Generals Base `.big` Archives** (from Generals install dir)

Case-insensitive path normalization (`/` vs `\`) is mandatory across all platforms (matching `TheSuperHackers/GeneralsGameCode` PR #3109).
