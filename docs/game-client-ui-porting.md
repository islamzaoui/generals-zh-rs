# Game Client & UI Porting Guide (Phases 3 & 5)

Reference: `external/generals-game-code/GeneralsMD/Code/GameEngine/Source/GameClient/`

## 1. `.wnd` GUI System (`sage-ui`)

- `.wnd` files define nested `GameWindow` trees with `WINDOWTYPE`, `SCREENRECT`, `STATUS`, `STYLE`, `ENABLEDRAWDATA`, `DISABLEDRAWDATA`, `HILITEDRAWDATA`, and callback names (`SYSTEMCALLBACK`, `INPUTCALLBACK`, `TOOLTIPCALLBACK`).
- Port `GameWindowManager` as a retained widget tree with explicit callback dispatchers registered by `game-client`.

## 2. `GeneralsMD` Drawables & Client State

- `Thing` splits into `Object` (authoritative simulation in `game-logic`) and `Drawable` (visual interpolation, W3D model instance, shadows, selection decals, health bars in `game-client`).
- `game-logic` must never read `Drawable` state—communication is strictly one-way (`game-logic` -> `game-client` events/snapshots).

## 3. Menu Flow Changes (Steamworks Multiplayer)

- **Main Menu (`MainMenu.wnd`)**:
  - Keep `SinglePlayer`, `Multiplayer`, `Replay`, `Options`, `Exit`.
  - **Remove** the `Online` (GameSpy) vs `Network` (LAN) submenu split.
  - Clicking **Multiplayer** routes directly to the **Network** screen (`LanLobbyMenu.wnd` / modernized Steam Network Lobby UI).
