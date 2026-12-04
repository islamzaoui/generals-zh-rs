# Steamworks Online Multiplayer Design (Phase 6)

Reference:
- C++ network layer: `GeneralsMD/Code/GameEngine/Source/GameNetwork/`
- Rust bindings: [`steamworks` crate on docs.rs](https://docs.rs/steamworks)
- Valve networking overview: [Steam Networking](https://partner.steamgames.com/doc/features/multiplayer/networking)

## 1. UI & UX Flow

The Online and Network destinations are separate and must remain separate.

1. **Keep Online**: Do not remove the Online tab/screen. Online is the internet multiplayer experience backed by Steamworks.
2. **Multiplayer button**: The Main Menu Multiplayer button opens **Online**, not Network.
3. **Keep Network unchanged**: The existing Network tab/screen remains available with its current local/direct networking behavior. Do not merge it into Online, silently change its transport, or route the Multiplayer button to it.
4. **Online lobby experience**:
   - **Host / Create Lobby**: Create a Steam lobby (friends-only or public) and publish compatibility metadata such as game version, mod hash, map, and open slots.
   - **Join Friends / Invites**: Support Steam friend invites and lobby-join callbacks.
   - **Browse Lobbies**: Request and filter public Steam lobbies by compatible game version and mod hash.
   - **Lobby state**: Synchronize map, player slots, factions, readiness, and chat through lobby metadata/messages.

## 2. Online Lockstep Transport over Steam

Zero Hour uses deterministic lockstep networking (`ConnectionManager`, `FrameDataManager`):
- Preserve the existing frame scheduling, `NetCommandMsg`, run-ahead, and `NetCRC` behavior.
- Carry Online peer traffic over Steam Networking Sockets / Steam Datagram Relay; use authenticated Steam identities and reliable/unreliable message lanes as required by packet type.
- Keep Steam callbacks and transport activity outside deterministic simulation state. They may enqueue validated network events; they must not mutate `GameLogic` directly.
- Do not change the separate Network screen's existing transport as part of this work.

Valve recommends the newer `ISteamNetworkingSockets` / `ISteamNetworkingMessages` interfaces rather than the deprecated legacy `ISteamNetworking` API. Steam P2P connections can use Steam Datagram Relay; initialize relay access during Steam networking startup.

## 3. Runtime Requirements and Current Status

The Windows runtime needs the matching Steamworks redistributable DLL beside the executable. Steamworks initialization must fail clearly when Steam is unavailable or the App ID is not configured.

**Implementation status:** This document is the target design, not a claim that Steam lobbies or lockstep transport are already implemented. Phase 6 checklist items remain incomplete until the corresponding code and integration tests exist.
