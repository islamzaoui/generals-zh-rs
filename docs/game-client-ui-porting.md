# Game Client & UI Porting Guide (Phases 3 & 5)

Reference: `external/generals-game-code/GeneralsMD/Code/GameEngine/Source/GameClient/`

## 1. `.wnd` GUI System (`sage-ui`)

- `.wnd` files define nested `GameWindow` trees with `WINDOWTYPE`, `SCREENRECT`, `STATUS`, `STYLE`, `ENABLEDRAWDATA`, `DISABLEDRAWDATA`, `HILITEDRAWDATA`, and callback names (`SYSTEMCALLBACK`, `INPUTCALLBACK`, `TOOLTIPCALLBACK`).
- Port `GameWindowManager` as a retained widget tree with explicit callback dispatchers registered by `game-client`.

## 2. `GeneralsMD` Drawables & Client State

- `Thing` splits into `Object` (authoritative simulation in `game-logic`) and `Drawable` (visual interpolation, W3D model instance, shadows, selection decals, health bars in `game-client`).
- `game-logic` must never read `Drawable` state—communication is strictly one-way (`game-logic` -> `game-client` events/snapshots).

## 3. Main Menu & Multiplayer Destinations

- **Main Menu (`MainMenu.wnd`)** keeps the SinglePlayer, Multiplayer, Online, Network, Replay, Options, and Exit entries where present in the source UI.
- Clicking **Multiplayer** opens the **Online** screen.
- **Online** is the Steamworks internet multiplayer experience: Steam sign-in availability, lobbies, friend invites, lobby browser, and Steam P2P transport.
- **Network** remains a separate screen and retains its existing local/direct networking behavior. Do not remove it, merge it into Online, or change its transport while implementing Steam Online.
