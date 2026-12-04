# Cross-Platform Roadmap

- **Primary Target**: Windows 10 / Windows 11 (`x86_64-pc-windows-msvc`).
- **Secondary Desktop Targets**: Linux (`x86_64-unknown-linux-gnu`), macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`).
- **Future Mobile Target**: Android (`aarch64-linux-android`).

## Abstraction Boundaries

- **Rendering**: `wgpu` targets DX12/Vulkan (Windows), Vulkan (Linux), Metal (macOS), and Vulkan/GLES3 (Android) without D3D8->DXVK translation overhead.
- **Windowing & Input**: `winit` handles desktop windows and Android `NativeActivity`/`GameActivity` lifecycles. Touch-specific gesture translation can be layered in `sage-platform` without polluting `game-logic`.
- **Filesystem**: All VFS paths are normalized to lowercase forward-slash keys so Linux/Android case-sensitive filesystems behave identically to Windows.
