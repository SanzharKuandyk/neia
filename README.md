# Neia

A multiplayer game template with shared config loading, lightweight mod manifests, a native client transport crate, and an authoritative server.
Change it as much as you want. Core idea that I wanted to abstract out server and client in a way that feels not a huge mess of logic at just server/game/mod.rs (you get the idea)
and add support for modding/overrides (though it's not that clean or simple).
Mostly Ai-assisted with my view on things and how they should work, reviewed by me.

Built on [Renet2](https://github.com/UkoeHB/renet2) + [axum](https://github.com/tokio-rs/axum), with optional Steam Networking Sockets transport.

## Crate structure

```text
neia_shared/   - shared types, config schemas, messages, deltas, registry contracts
neia_config/   - config loading from configs/
neia_mod/      - lightweight mod manifest scanning
neia_client/   - runtime-selectable Renet2 Netcode/Steam client wrapper
neia_defaults/ - built-in core plugin with lobby messages and deltas
neia_logic/    - your game logic
neia_server/   - authoritative server
```

## Configs

Runtime config lives under `configs/`:

- `configs/app.toml` for server, client, network, lobby, HTTP, shutdown, and mod settings
- `configs/game.toml` for game rules

Both client and server should read from the same config source instead of duplicating transport settings.

Transport defaults to netcode:

```toml
[transport]
mode = "netcode"
# steam_app_id = 480
```

Steam dependencies are not included in default builds. Enable them explicitly:

```bash
cargo run -p neia_server --features steam -- --transport steam --steam-app-id 480
```

Steam mode uses the logged-in Steam client as a listen host. Clients connect directly with the host's Steam ID; lobby discovery is intentionally outside the transport layer.

Client connection targets use one public API:

```rust,ignore
use neia_client::{
    ConnectTarget, LocalConnectInfo, NetcodeConnectTarget,
};

let netcode = ConnectTarget::Netcode(NetcodeConnectTarget::Local(LocalConnectInfo {
    server_addr: "127.0.0.1:5000".parse()?,
    protocol_id: 2,
}));

#[cfg(feature = "steam")]
let steam = ConnectTarget::Steam(neia_client::SteamConnectInfo {
    app_id: 480,
    host_steam_id: 76561190000000000,
});
```

Upgrade both peers together when migrating from Renet. The sample configuration uses protocol ID 2.

## Joining a session

Teams are off by default. With `lobby.teams_enabled = true`, the server creates numbered teams when the lobby opens. It uses `min_teams` for the initial count and `max_teams` as the limit. A player can request a team ID or let the server choose the least populated team with an open slot. With teams disabled, the server clears team preferences.

For secure Netcode, post a JSON `JoinRequest` to `/connect`, for example `{"name":"Alex"}`. Deserialize the reply as `neia_shared::JoinResponse` and pass it to `Client::connect_with_grant(network, &grant)`. Store the private `resume_token` and include it with the next join request to reclaim the server-issued player ID. Use HTTPS for remote token requests.

The server accepts one active connection per player. After disconnect, the token remains valid for `server.resume_window_seconds` (300 by default). Disconnect releases the player's slot and removes their character from the session. Tokens live in server memory. Steam uses the platform identity when a player returns. Local and explicitly unauthenticated Netcode use the supplied client identity.

Once admitted, the client receives `ClientEvent::Joined { tick, snapshot }`. Use the snapshot to initialize the local roster and session state, then apply the delta batches from the same poll in order. The snapshot includes the assigned player identity, teams, and either lobby readiness or current game players. A game plugin can register a `GameSnapshotWriter` through `RegistryBuilder::register_game_snapshot` to add a player-specific delta to the initial batch.

Use `client.send(&message)` for reliable system and gameplay requests, including built-in chat.
`client.poll_events()` advances the transport and returns events and delta batches.
`client.status()` and `client.round_trip_time()` expose the connection state and latency to the game.

## Mods

`neia_mod` scans `mods/*/mod.toml` and exposes loaded manifest metadata. The template does not do dynamic loading yet, but it gives you a clean extension point and a shared location for mod resources.

## Quick start

```bash
cargo run -p neia_server --bin neia_server_bin
```

The server reads config from the workspace root by default. You can override the root with:

```bash
cargo run -p neia_server --bin neia_server_bin -- --root path/to/project
```
