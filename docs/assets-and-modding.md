# Standalone Assets & /mods Loading Specification

The game is a standalone executable that **requires a legal Generals install and a legal Zero Hour install** and imports assets from them at runtime. No EA assets are shipped or committed. This is a deliberate deviation from upstream, which runs from inside the game directory.

## 1. Installation discovery

The executable ships no EA game data. At startup, call the public sage_vfs::discover_asset_locations API. It resolves both the original Generals installation and the Zero Hour installation using this precedence:

1. Command-line overrides:
   - --generals-dir <path>
   - --zh-dir <path> (also accepts --zero-hour-dir)
   - --mods-dir <path>
   - --user-maps-dir <path>
   - --config <path>
2. generals-zh.toml under the platform user configuration directory. Paths are configured in a [paths] table:

       [paths]
       generals_dir = "C:/Games/Generals"
       zero_hour_dir = "C:/Games/Zero Hour"
       mods_dir = "./mods"
       user_maps_dir = "C:/Users/Player/Documents/Command and Conquer Generals Zero Hour Data/Maps"

   mods_dir defaults to ./mods relative to the process working directory. Configured relative paths are interpreted relative to the process working directory.
3. On Windows, the original game registry values used by the pinned C++ implementation:
   - HKCU then HKLM, SOFTWARE\Electronic Arts\EA Games\Generals, value InstallPath.
   - HKCU then HKLM, SOFTWARE\Electronic Arts\EA Games\Command and Conquer Generals Zero Hour, value InstallPath.
   Both 32-bit and 64-bit registry views are queried. This matches GeneralsMD/Code/GameEngine/Source/Common/System/registry.cpp at the pinned upstream revision.
4. Steam libraries are collected from standard Steam install locations and steamapps/libraryfolders.vdf (both older flat entries and the newer path form). The steamapps/common game folders are scanned for the required archive names rather than depending on a fixed App ID. EA App install roots under ProgramFiles/EA Games and ProgramFiles(x86)/EA Games are also scanned.

If the Zero Hour install contains a ZH_Generals, Generals, or BaseGame child with the base Generals archive set, that child can supply the base-game path.

## 2. Asset validation

Before returning an AssetLocations, discovery verifies that both game directories exist and that these core archives are present (case-insensitive, recursively searched):

- Generals: Textures.big, Terrain.big, W3D.big, Audio.big.
- Zero Hour: TexturesZH.big, W3DZH.big, INIZH.big.

PatchZH.big is optional because clean and patched distributions differ. Other archives are mounted automatically when found. The duplicate Zero Hour archive at Data/INI/INIZH.big is deliberately skipped, matching the pinned BIGFileSystem.cpp CRC workaround; the root INIZH.big remains the required archive. Missing core archives return a descriptive VfsError; there are no game-asset fallbacks bundled in the executable.

The default user-map override directory is Documents/Command and Conquer Generals Zero Hour Data/Maps. It is mounted only when it exists. --user-maps-dir and paths.user_maps_dir can override it.

## 3. Archive formats

The pinned Generals / Zero Hour C++ source (Core/GameEngine/Source/Common/System/BIGFileSystem.cpp) accepts BIGF. Its header stores the archive size as little-endian u32; the file count, first-data offset, per-file offsets, and per-file sizes are big-endian u32. Directory records begin immediately after the 16-byte header and contain an offset, size, and NUL-terminated relative path.

The reader also accepts BIG4, the later SAGE identifier documented with the same 16-byte header and directory record layout. The pinned Zero Hour source itself only recognizes BIGF; BIG4 support is provided for compatible later-SAGE archives and is covered by a synthetic fixture rather than a retail Zero Hour asset.

Both variants are memory-mapped read-only. Archive names are indexed case-insensitively with forward-slash normalization. Invalid headers, truncated directory records, overlong paths, duplicate normalized entries, and out-of-range data regions are rejected.

## 4. Virtual-file mount precedence

Mounts are applied from highest to lowest priority. The first matching virtual path wins:

1. Mod loose files below ./mods/.
2. Mod .big archives below ./mods/, processed in reverse lexical order. This preserves the legacy overwrite=true behavior in which the later archive in the sorted enumeration becomes the highest-priority copy.
3. Zero Hour user loose files from the Documents Maps directory.
4. Zero Hour .big archives, discovered recursively and processed in lexical order. This places PatchZH.big before names such as TexturesZH.big.
5. Generals base .big archives, discovered recursively and processed in lexical order.

This intentionally keeps the Zero Hour archive layer above the Generals base layer, matching BIGFileSystem::init() in the pinned upstream source. All virtual paths normalize / and \, ignore . components, reject .. traversal, and use case-insensitive ASCII lookup.
