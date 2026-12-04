# Steamworks Multiplayer Design (Phase 6)

Reference:
- C++ network layer: `GeneralsMD/Code/GameEngine/Source/GameNetwork/`
- Rust bindings: [`steamworks` crate on docs.rs](https://docs.rs/steamworks) (`Matchmaking`, `NetworkingSockets`, `NetworkingMessages`)

## 1. UI & UX Flow Changes

1. **Remove Online Screen**: Legacy GameSpy login, buddy list, and `WOL`/`GameSpy` screens are omitted.
2. **Direct-to-Network**: Clicking **Multiplayer** in the Main Menu opens the **Network** screen immediately.
3. **Steam Network Integration**:
   - **Host / Create Lobby**: Calls `Matchmaking::create_lobby(LobbyType::FriendsOnly | LobbyType::Public, max_players)` and publishes host metadata (`map`, `game_version`, `mod_hash`, `slots`) via `set_lobby_data`.
   - **Join Friends / Invites**: Uses Steam Friends overlay (`Friends::activate_game_overlay_invite_dialog`) and `NewUrlLaunchParameters` / `GameLobbyJoinRequested` callbacks.
   - **Browse Lobbies**: Calls `Matchmaking::request_lobby_list()` with filters for compatible `game_version` and `mod_hash`, replacing the LAN-only broadcast list.
   - **Direct / LAN Fallback**: Optional local/direct connection support remains available alongside Steam lobbies.

## 2. Lockstep Transport over Steamworks

Zero Hour uses a deterministic **lockstep** RTS networking model (`ConnectionManager`, `FrameDataManager`):
- Every player sends `NetCommandMsg`s for `frame + run_ahead` to all peers.
- Replace raw UDP sockets (`Transport` / `UDP`) with `steamworks::NetworkingSockets` (encrypted, NAT-punched via Steam Datagram Relay, reliable/unreliable lanes).
- Preserve `NetCRC` periodic checksum verification so desyncs are caught identically to retail/TheSuperHackers builds.

## 3. Redistributable Requirement

At runtime on Windows 10/11, `steam_api64.dll` (from the Steamworks SDK `redistributable_bin/win64/`) must sit next to `generals-zh.exe`.
