# Apothic Spawners for Horizon

A clean-room Rust rewrite of [Apothic Spawners](https://github.com/Shadows-of-Fire/Apothic-Spawners)
2.0.1 (MIT) for Horizon at pin `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`
(horizon-mixins `e59da909…`, launcher 0.2.110, `package_format` 6, `content_api` "0.2").

This is one flat SDK-v2 `.hmod`: `horizon-mod.toml` + `Cargo.toml` + `src/` (the
`impl mod_api::Hooks` and its Parts) + `assets/` and `data/` (the carried
content). The retired `.hnmod` bundle and its `mixins/` helpers are kept on disk
as history only.

Upstream replaces vanilla's spawner block entity and item. Horizon content mods
cannot replace a vanilla block, so this port adds `apothic_spawners:spawner` (the
vanilla spawner model and settings) and bridges the vanilla block: its silk-touch
drop becomes ours, our item converts it in place, and modifier/egg clicks work on
both.

## What works

- Spawn egg sets the spawner's mob.
- `min_delay`/`max_delay`/`spawn_count`/`max_nearby`/`player_range`/
  `spawn_range`/`initial_health` and the `ignore_players`, `redstone_control`,
  `no_ai`, `silent`, `youthful`, `burning` stats.
- The upstream modifier items and their quartz-offhand inverses.
- Silk-touch drops keep the mob and stats; placing the dropped stack restores them.
- A vanilla spawner broken with silk touch drops the Apothic spawner with its
  mob and vanilla settings; our item used on one converts it in place.
- The unstable detonation: an explosion that would break the spawner spares it
  and starts a 60-tick countdown; when it ends the spawner explodes (radius 8),
  spawns a cluster of the contained mob and scatters the unstable loot table.

## Not ported

`ignore_conditions`/`ignore_light` are stored but inert (the pin's spawn helpers
do not run vanilla spawn-rule checks); `echoing`, the capturing enchantment, the
client-side spinning mob, item tooltips and the JEI/Jade/TOP/advancement glue are
gaps. See `notes.md` for the coverage table and the reasons.

## Build and test

The slice pipeline is hosted (GitHub Actions, Tier G):

```sh
ports/tools/gh-slice.sh prepare apothic_spawners
ports/tools/gh-slice.sh dispatch apothic_spawners --backend github
ports/tools/gh-slice.sh watch-bg apothic_spawners <run-id>
ports/tools/gh-slice.sh await apothic_spawners <run-id>
ports/tools/gh-slice.sh mirror apothic_spawners <run-id>
```

The workflow runs fmt/test/clippy, builds the package twice (byte-identical),
runs `cargo horizon-mod check` and `fits`, and runs `tools/e2e.sh` plus its
inverted `SELFTEST` leg. Do not run cargo on the dev host (the local-build guard
refuses it).

Minecraft assets come only from `26.3.zip` and the prepared root
`/home/adlf/Desktop/horizon/.local/horizon-client/26.3`.

## Licence

The code is MIT (upstream). The carried assets are All Rights Reserved upstream,
so this port is local-only forever and is never published.
