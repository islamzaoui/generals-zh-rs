# Multiplayer Design: Network (as-is) and Online (Steam) (Phase 6)

Reference:
- Upstream network core: `Core/GameEngine/Source/GameNetwork/` (`ConnectionManager`, `Connection`, `FrameData*`, `NetPacket*`, `NetCommand*`, `Transport`, `udp`, `LANAPI*`, `NAT`, `FirewallHelper`, `IPEnumeration`, `DisconnectManager`, `FileTransfer`, `GameInfo`, `LANGameInfo`).
- Upstream UI: `GeneralsMD/Code/GameEngine/Source/GameClient/GUI/GUICallbacks/Menus/` (`MainMenu.cpp`, `LanLobbyMenu.cpp`, `LanGameOptionsMenu.cpp`, `LanMapSelectMenu.cpp`, `NetworkDirectConnect.cpp`) and `GeneralsMD/Code/GameEngine/Source/GameNetwork/` (the `GameSpy*` / `WOL*` files that Online replaces).
- Rust bindings: [`steamworks` crate](https://docs.rs/steamworks); Valve [Steam Networking](https://partner.steamgames.com/doc/features/multiplayer/networking).

## 1. Two Modes, One Lockstep Core

Main Menu: **Multiplayer** reveals a drop-down with **Online** and **Network** (upstream behavior, see [`game-client-ui-porting.md`](game-client-ui-porting.md) §3).

| | Network | Online |
| --- | --- | --- |
| Upstream | `LanLobbyMenu`, `LANAPI`, `NetworkDirectConnect` | `GameSpy*` / `WOL*` (not ported) |
| Rust | Ported 1:1 | Remade on Steam |
| Discovery | LAN UDP broadcast / direct IP | Steam lobbies, lobby browser, friend invites |
| Transport | upstream `Transport` over UDP (`udp.cpp`) | Steam Networking Sockets (Steam Datagram Relay) |
| NAT traversal | upstream `NAT` / `FirewallHelper` behavior | handled by Steam relay; `NAT.cpp` not used |

Both modes sit on the **same** lockstep stack: `ConnectionManager`, `FrameDataManager`, `NetCommandMsg`, run-ahead, `DisconnectManager`, and `NetCRC` verification. Introduce a `Transport` abstraction in `game-network` (send/receive datagrams to a player slot) with two implementations: `UdpTransport` (Network) and `SteamTransport` (Online). Neither implementation may reach into `game-logic`; they only enqueue validated network events.

Non-retail rule: port the non-retail branch of `RETAIL_COMPATIBLE_NETWORKING`. Wire compatibility with retail clients is not a goal; builds of this project only need to talk to each other (include the project version and a protocol version in the handshake/lobby data and reject mismatches).

## 2. Network Mode (port as-is)

- Port `LANAPI` discovery/lobby protocol, the direct-connect screen, game setup/options/map-select screens, and the shared game-info structures as upstream has them.
- Behavior, UI flow, and message sequence follow the source; do not route any of this through Steam.

## 3. Online Mode (Steam)

Replaces GameSpy/WOL screens with Steam-backed equivalents:

1. **Sign-in / availability**: initialize Steam; if Steam is not running or init fails, Online shows a clear error and Network keeps working.
2. **Lobbies**: create (friends-only or public), join, leave. Publish lobby metadata: project tag, project version, protocol version, mod hash, map, slot count, open slots, host name.
3. **Lobby browser**: request the public lobby list and filter on the **project tag** (required, see §4), compatible version, and optionally mod hash/map.
4. **Friends & invites**: Steam friend invites, join-from-friend, overlay join callbacks, and rich presence.
5. **Lobby state**: map, player slots, factions/colors, readiness, and chat via lobby metadata and lobby chat messages; map transfer reuses the `FileTransfer` logic over the Steam transport.
6. **Match start**: when the host starts, peers open Steam Networking Sockets connections (identified by Steam IDs), then the normal lockstep game start sequence runs over `SteamTransport`.

Use `ISteamNetworkingSockets` (and Steam Datagram Relay; call the relay-network-access initialization at startup). Do not use the deprecated legacy `ISteamNetworking` P2P API. Use reliable/unreliable lanes according to upstream packet needs. Run Steam callbacks on the main thread, translate them into internal events, and never mutate `GameLogic` from a callback.

## 4. Testing with Steam App ID 480 (Spacewar)

- Development and tests use App ID **480**. Provide it via a gitignored `steam_appid.txt` next to the executable (already in `.gitignore`) or a config/CLI value; never hard-code it so a production App ID can replace it later.
- App ID 480 is shared by every developer using Spacewar, so **its lobby list contains unrelated lobbies**. Always set a project-specific lobby metadata key (for example `generals_zh_rs = <project-version tag>`) and use a string filter on it in every lobby search. Never join or display lobbies that lack it.
- Two Steam accounts (two machines or one machine plus a second account) are needed to test Online; Network can be tested with two instances on one machine.
- The matching Steamworks redistributable library (`steam_api64.dll` on Windows) must sit beside the executable. Initialization must fail clearly (not panic) if Steam or the App ID is unavailable. Unit tests must not require a running Steam client; put Steam calls behind a trait so lobby and transport logic can be tested with fakes.

## 5. Status

This document is the target design. Nothing in Phase 6 is implemented yet; the Phase 6 checklist in [`plan.md`](../plan.md) tracks real progress.
