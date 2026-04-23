# Neia

A multiplayer game template with shared config loading, lightweight mod manifests, a native client transport crate, and an authoritative server.
Change it as much as you want. Core idea that I wanted to abstract out server and client in a way that feels not a huge mess of logic at just server/game/mod.rs (you get the idea)
and add support for modding/overrides (though it's not that clean or simple).
Mostly Ai-assisted with my view on things and how they should work, reviewed by me.

Built on [renet](https://github.com/lucaspoffo/renet) + [axum](https://github.com/tokio-rs/axum).

## Crate structure

```text
neia_shared/   - shared types, config schemas, messages, deltas, registry contracts
neia_config/   - config loading from configs/
neia_mod/      - lightweight mod manifest scanning
neia_client/   - native renet client transport wrapper
neia_defaults/ - built-in core plugin with lobby messages and deltas
neia_logic/    - your game logic
neia_server/   - authoritative server
```

## Configs

Runtime config lives under `configs/`:

- `configs/app.toml` for server, client, network, lobby, HTTP, shutdown, and mod settings
- `configs/game.toml` for game rules

Both client and server should read from the same config source instead of duplicating transport settings.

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
