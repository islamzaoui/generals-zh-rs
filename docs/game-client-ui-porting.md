# Game Client & UI Porting Guide (Phases 3 & 5)

Reference:
- `external/generals-game-code/Core/GameEngine/Source/GameClient/` (`GameText.cpp`, `GUI/`, `Drawable/`, `Input/`, `Terrain/`, `FXList.cpp`, `View.cpp`, `VideoPlayer.cpp`, ...)
- `external/generals-game-code/GeneralsMD/Code/GameEngine/Source/GameClient/` (`Drawable.cpp`, `GameClient.cpp`, `InGameUI.cpp`, `GUI/GUICallbacks/Menus/`, ...)

## 1. `.wnd` GUI System (`sage-ui`)

- `.wnd` files define nested `GameWindow` trees with `WINDOWTYPE`, `SCREENRECT`, `STATUS`, `STYLE`, `ENABLEDRAWDATA`, `DISABLEDRAWDATA`, `HILITEDRAWDATA`, and callback names (`SYSTEMCALLBACK`, `INPUTCALLBACK`, `TOOLTIPCALLBACK`).
- The `sage-ui::window_manager` retained widget tree owns WND lifecycle, hit-testing, modal/capture behavior, focus/tab order, draw traversal, and callback bubbling. `game-client::GameClientUi` owns the manager for the client, forwards lifecycle/mouse/key/draw operations, and delivers typed gadget notifications to a shell dispatcher. Native `winit` event conversion stays at the platform/application boundary. `GameClientUi::process_mouse` also translates pointer-region changes into gadget hover state, forwards left/right button transitions, and drives slider drag updates using the manager's grab target. Mouse-wheel list scrolling and native event conversion remain pending.
- Fonts: the original draws through Windows GDI-backed `DisplayString`/font code. `sage-ui` now has a platform-neutral font cache, `GlobalLanguage` resolution scaling, glyph-atlas builder, text measurement/wrapping, and a `GlyphRasterizer` backend interface. A concrete platform rasterizer, renderer texture upload/draw path, and retail-metric comparison remain before menus can rely on it.
- 2D mouse cursors are declared in `Mouse.ini` and use a `Texture.tga` single frame or numbered TGA frame sequences (`Frames`, `FPS`, `Loop`, `HotSpot`); W3D model/animation cursor resources are a separate path. `MappedImage` definitions identify texture-atlas rectangles and may declare clockwise-packed rotation.
- Gadget state and input transitions live in sage-ui::gadget. The engine-only control layer covers push buttons, checkboxes, radio buttons, horizontal/vertical sliders, static-text labels, percentage progress bars, filtered text-entry fields, scroll list boxes, combo boxes, and tab controls. It emits typed selection, text, slider, list, combo, tab, and focus messages; the game-client layer will translate those messages into shell callbacks. Combo popup/row rendering, list cell drawing, tab-label drawing, and full gadget draw-state integration remain follow-up work.
- Localization: `generals.csf` via `GameText.cpp`.

## 2. `GeneralsMD` Drawables & Client State

- `Thing` splits into `Object` (authoritative simulation in `game-logic`) and `Drawable` (visual interpolation, W3D model instance, shadows, selection decals, health bars in `game-client`).
- `game-logic` must never read `Drawable` state. Communication is strictly one-way (`game-logic` -> `game-client` events/snapshots), as in the dependency graph in [`architecture-overview.md`](architecture-overview.md).

## 3. Main Menu & Multiplayer Destinations

Mirror upstream `MainMenu.cpp` / `MainMenu.wnd` flow:

- The **Multiplayer** button does not open a screen directly. It reveals the multiplayer drop-down (`DROPDOWN_MULTIPLAYER`) whose entries are **Online** (`MainMenu.wnd:ButtonOnline`) and **Network** (`MainMenu.wnd:ButtonNetwork`). Keep this structure, its transitions, and the shell script hooks (`SHELL_SCRIPT_HOOK_MAIN_MENU_NETWORK_SELECTED`, etc.).
- **Network** pushes `Menus/LanLobbyMenu.wnd` and keeps upstream LAN/direct-connect behavior unchanged.
- **Online** is the Steamworks internet experience that replaces the GameSpy/WOL screens (`StartPatchCheck()` and other GameSpy-only steps are dropped). Its screens are new Rust-side layouts/callbacks listed in [`steamworks-multiplayer.md`](steamworks-multiplayer.md).
- Do not merge Network and Online, and do not change Network's transport.
