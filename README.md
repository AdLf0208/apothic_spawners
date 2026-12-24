# Apothic Spawners for Horizon

A clean-room Rust rewrite of [Apothic Spawners](https://github.com/Shadows-of-Fire/Apothic-Spawners)
2.0.1 (MIT) for Horizon at pin `ee172b7b26ebc080a62d0914363e5e3c4de68c84`
(horizon-mixins `4b21053b…`, launcher 0.2.123, game 26.4.1, `package_format` 6,
`content_api` "0.2").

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

- Spawn egg sets the spawner's mob; a spawn egg whose mob is in the mod's own
  `apothic_spawners:blacklisted_from_spawners` tag (an elder guardian, a
  warden) is refused instead, on our spawner and on the vanilla bridge, and
  the stack is not spent.
- `min_delay`/`max_delay`/`spawn_count`/`max_nearby`/`player_range`/
  `spawn_range`/`initial_health` and the `ignore_players`, `redstone_control`,
  `no_ai`, `silent`, `youthful`, `burning` stats.
- The upstream modifier items and their quartz-offhand inverses.
- The modifier items' own tooltips: each names the stat it changes, the stat's
  description and the bounds its recipe declares, and says the item is used on
  a spawner by right click; quartz in the offhand describes the inverse recipe
  instead and says the catalyst is not consumed.
- Silk-touch drops keep the mob and stats; placing the dropped stack restores them.
- A vanilla spawner broken with silk touch drops the Apothic spawner with its
  mob and vanilla settings; our item used on one converts it in place.
- The unstable detonation: an explosion that would break the spawner spares it
  and starts a 60-tick countdown; when it ends the spawner explodes (radius 8),
  spawns a cluster of the contained mob and scatters the unstable loot table.
  A vanilla spawner caught in a blast is converted to ours in place and armed
  the same way (upstream replaces the vanilla block entity, so an upstream
  vanilla spawner would go unstable too).
- The contained mob's spawn egg is drawn spinning inside the spawner: the
  egg is the game's own item model, resolved at runtime from the installed
  files (the port carries no entity model, layer or texture table), and the
  spin follows the block entity's saved countdown, as vanilla's spawner
  renderer does. A mob with no spawn egg draws nothing.
- The capturing enchantment: a mob killed by a weapon carrying it drops its
  spawn egg at 0.5% a level (upstream's `0.005 * level`), skipping the entity
  types in the mod's own `apothic_spawners:blacklisted_from_spawners` tag.
- A spawn egg whose mob that tag names says on its tooltip that it cannot be
  used on a spawner, the same rule that refuses the use.
- The spawner item's own stat tooltip: a stack carrying saved stats lists them
  while Shift is held (the six vanilla numbers always; the health percentage,
  the flags that are on and the echoing level only when set), and shows a hint
  line otherwise.
- The config file (`config/apothic_spawners/apothic_spawners.cfg`, upstream's
  keys and format): `Spawner Silk Level` (the silk-touch level a harvest needs;
  -1 never drops, 0 always), `Spawner Silk Damage` (the wear a silk harvest
  costs), `Spawners Drop Empty` (a dropped spawner carries no mob and a zero
  countdown), and `Entity Despawn Delay` (how long a spawner-spawned mob is kept
  from despawning). Read at launch and re-read when the file changes.
- Echoing: a spawner-spawned mob carries the spawner's echoing level, and at its
  death its loot table is rolled once more per level and its dropped experience
  is multiplied by `1 + level` (upstream's `ASEvents.handleEchoing` /
  `handleEchoingXp`).
- The no-AI "movable" rule: a spawner's no-AI mobs (and their passengers)
  carry upstream's movable flag; a no-AI movable mob refuses its own
  enderman/shulker teleport, `/tp` and `/spreadplayers`; a tagged AI mob or a
  non-mob carrying the flag still moves; and a slime's split passes the flag
  to its children.
- `ignore_conditions`/`ignore_light`: the spawner checks vanilla's light-based
  monster spawn rule (`Monster.isDarkEnoughToSpawn` via the pin's light reads)
  and the two stats bypass it — `ignore_light` the light check alone,
  `ignore_conditions` the whole condition check.

## Not ported

The movable rule's travel half (a no-AI
mob moving on its own input) has no pin surface (no move-input read or travel
call); the advancement tree is `blocked(no-advancement-trigger-registration)`
(the pin's data validator rejects a mod's trigger id in `minecraft:trigger_type`,
and the mod API cannot register one); the JEI/Jade/TOP glue is a gap. See
`notes.md` for the coverage table and the reasons.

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

Minecraft assets come only from the prepared 26.4.1 root
(`~/.cache/horizon-e2e/root/data/horizon-launcher/versions/nightly-2026-12-24-ee172b7/.local/horizon-client/26.4.1`
or the workflow-prepared root); `26.3.zip` is the ATM10 pack manifest, not assets.

## Licence

The port code is MIT, as upstream is: Apothic Spawners, Copyright (c) 2024-2025
Stormraven Studios, LLC, is attributed in `LICENSE`. Upstream reserves its art
assets (`LICENSE_ASSETS`), so this port ships no upstream art: the carried JSON
is the campaign's own (assets) or the mod's data files, and every texture is
the game's own, resolved at runtime. See `LICENSE` for the full split.
