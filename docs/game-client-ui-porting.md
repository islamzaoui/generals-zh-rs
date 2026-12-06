# Game Client & UI Porting Guide (Phases 3 & 5)

Reference:
- `external/generals-game-code/Core/GameEngine/Source/GameClient/` (`GameText.cpp`, `GUI/`, `Drawable/`, `Input/`, `Terrain/`, `FXList.cpp`, `View.cpp`, `VideoPlayer.cpp`, ...)
- `external/generals-game-code/GeneralsMD/Code/GameEngine/Source/GameClient/` (`Drawable.cpp`, `GameClient.cpp`, `InGameUI.cpp`, `GUI/GUICallbacks/Menus/`, ...)

## 1. `.wnd` GUI System (`sage-ui`)

- `.wnd` files define nested `GameWindow` trees with `WINDOWTYPE`, `SCREENRECT`, `STATUS`, `STYLE`, `ENABLEDRAWDATA`, `DISABLEDRAWDATA`, `HILITEDRAWDATA`, and callback names (`SYSTEMCALLBACK`, `INPUTCALLBACK`, `TOOLTIPCALLBACK`).
- The `sage-ui::window_manager` retained widget tree owns WND lifecycle, hit-testing, modal/capture behavior, focus/tab order, draw traversal, and callback bubbling. `game-client::GameClientUi` owns the manager, forwards lifecycle/mouse/key/draw operations, delivers typed gadget notifications, routes list-box wheel input, exposes focused key/text entry points, and tracks tooltip hover delay. The launcher adapts native Winit pointer/button/wheel/key/committed-text events. WND enabled/disabled/hilited fills and borders, mapped-image atlas quads, glyph text, delayed static tooltips, and basic mutable-control visuals are batched into the 2D overlay.
- Fonts: the original draws through Windows GDI-backed `DisplayString`/font code. `sage-ui` provides the platform-neutral font cache, GlobalLanguage scaling, glyph atlas/layout, and `GlyphRasterizer` interface. `sage-platform::PlatformFontRasterizer` uses `ab_glyph`; the launcher discovers fonts, builds/uploads glyph atlases, and draws WND labels/tooltips. Retail metric/visual comparison remains.
- 2D mouse cursors are declared in `Mouse.ini` and use a `Texture.tga` single frame or numbered TGA frame sequences (`Frames`, `FPS`, `Loop`, `HotSpot`); W3D model/animation cursor resources are a separate path. `MappedImage` definitions identify texture-atlas rectangles and may declare clockwise-packed rotation.
- Gadget state and input transitions live in sage-ui::gadget. The engine-only control layer covers push buttons, checkboxes, radio buttons, horizontal/vertical sliders, static-text labels, percentage progress bars, filtered text-entry fields, scroll list boxes, combo boxes, and tab controls. It emits typed selection, text, slider, list, combo, tab, and focus messages. The client has a first draw pass for checkbox/radio markers, slider tracks/thumbs, progress fills, list selection rows, combo dropdown rows, tab strips, and list column/cell content; full retail skins and dynamic shell callback/message parity remain.
- Transitions: mounted `WindowTransitions` INIs are parsed into named groups with per-window frame delays and `FireOnce`; `GameClientUi` schedules current/pending/reversed groups and the Main Menu starts configured groups on dropdown and faction-hover changes. The 2D overlay supports `WINFADE`, bounds-based scale, `FLASH`/`BUTTONFLASH`, `TEXTTYPE`, forward and reverse `COUNTUP`, `TEXTONFRAME`, `FULLFADE`, `SCREENFADE`, and typed `REVERSESOUND`/transition sound cues. MAINMENUSCALEUP copies the source button's disabled artwork onto MainMenu.wnd:WinGrowMarker and interpolates it to the marker bounds. MAINMENUMEDIUMSCALEUP draws the source's enabled art while expanding toward the source-name + Medium sibling's size; MAINMENUSMALLSCALEDOWN copies enabled art onto the source-name + Small sibling and draws the centered contraction. All three implement the upstream endpoint swaps and reverse pass. ControlBarScheme now parses Side, ScreenCreationRes and GenArrow, loads mounted scheme INIs from the default and game directories through the VFS preprocessor, selects the side/small variant using upstream resolution rules, and resolves GenArrow to MappedImage. The live ControlBarArrow overlay still needs the active game side and ControlBar.wnd:ButtonGeneral geometry; remaining GWM callback side effects and retail visual comparison remain.
- Video: `Video.ini` populates the retained video player. Supported `SAGEVID` frames are decoded through the safe X8R8G8B8 buffer, retained as RGBA pixels, uploaded into a reusable GPU texture, and presented in an aspect-preserving full-screen pass before the shell UI/world. The last frame survives renderer/device recreation; playback completion returns to the retained shell UI. `.bik` probing retains metadata only: frame decoding and movie audio remain unavailable without the licensed Bink provider.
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
