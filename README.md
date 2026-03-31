# Neia

A multiplayer game server template built on [renet](https://github.com/lucaspoffo/renet) + [axum](https://github.com/tokio-rs/axum).

Clone, rename, and build your game on top. Provides lobby management, a plugin/registry system for messages and deltas, and an HTTP control plane out of the box.

## Crate structure

```
neia_shared/    — Types shared across server, client, and plugins (messages, deltas, errors, traits)
neia_defaults/  — Core plugin: lobby messages (ready, start, chat, teams) and their deltas
neia_server/    — Server binary + library (tick loop, session state machine, HTTP API)
neia_logic/     — Your game logic (empty by default)
```

## Quick start

```bash
cp .env.example .env   # configure ports, protocol ID, limits
cargo run -p neia_server
```

The server starts two services:
- **UDP game server** (renet) — handles real-time client connections
- **HTTP server** (axum) — admin/control endpoints

## Adding your game

### 1. Define messages and deltas

In your own plugin crate (or in `neia_defaults`):

```rust
// A message the client sends
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attack { pub target_id: Uuid }

impl Message for Attack {
    fn name(&self) -> &'static str { "game.attack" }
}

// A delta the server broadcasts
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerDamaged { pub player_id: Uuid, pub damage: i32 }

impl Delta for PlayerDamaged {
    fn delta_type(&self) -> &'static str { "game.player_damaged" }
}
```

### 2. Create a plugin

```rust
pub struct MyGamePlugin;

impl Plugin for MyGamePlugin {
    fn info(&self) -> PluginInfo {
        PluginInfo::new("my_game", "0.1.0")
    }

    fn build(&self, registry: &mut RegistryBuilder) {
        registry
            .register_message::<Attack>("game.attack")
            .register_delta::<PlayerDamaged>("game.player_damaged");
    }
}
```

### 3. Register it in `main.rs`

```rust
let mut builder = RegistryBuilder::new();
builder.add_plugin(&CorePlugin);
builder.add_plugin(&MyGamePlugin);
let registry = builder.build();
```

## Key concepts

- **Messages** — client-to-server inputs. System messages (`sys.*`) are handled by the server directly. Game messages go through your `MessageHandler` + `MessageValidator`.
- **Deltas** — server-to-client state changes, batched per tick and sorted by priority (Critical > High > Normal > Low).
- **SessionState** — `Lobby -> InGame -> Finished` state machine. The lobby validates teams, readiness, and player caps before allowing game start.
- **Registry** — immutable after startup. All message/delta types are registered via plugins at init.

## Configuration

All server config is loaded from environment variables. See `.env.example` for the full list.

You can also load from a YAML config file — see `neia_server/src/config/loaders/`.

## License

MIT
