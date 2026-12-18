# Apothic Spawners — probe findings

**Decision: feasible; ported as a new spawner block with a vanilla-spawner
bridge.** No pin API is missing for the chosen slice.

## Question

Upstream replaces vanilla's spawner block entity and item at runtime. Can the
pin (c9d474d) read and write a spawner's block entity — its mob type, delays
and modifiers — and spawn mobs from it?

## Evidence at the pin

- `Game::new_block_entity` (`crates/horizon-client/src/game/native_hooks.rs`)
  first calls `BlockEntity::for_block(name)`, which only knows exact vanilla
  ids (`minecraft:spawner` included); a mod block's id falls through to
  `native_block_entity` (API 15). So a content block can own a mod block
  entity with arbitrary NBT, saved with the chunk.
- `native_block_entity_ticks` (API 15) marks the block's states ticking;
  `native_block_entity_tick` (API 17) receives the `ModBlockEntity` and the
  game every server tick, so `mob`, `delay` and every stat are read and
  written there.
- `native_spawn_mob(dimension, kind, pos, &NativeSpawn)` (API 37) spawns and
  finalizes a mob and returns its id; `game.mobs` exposes `no_ai`, `silent`,
  `fire_ticks`, `attrs.max_health` and `mobs::finalize::set_baby`, so the
  spawner's per-mob modifiers apply.
- `native_neighbor_signal` (API 96) gives the six-neighbour redstone signal
  for `redstone_control`.
- `alive_player_near` and `native_mobs` give the player-range and nearby-mob
  checks.
- `use_item_on` (API 13), `place_block`/`destroy_block` (API 14) and
  `loot_drops` (API 75) carry the modifier click, the dropped item's stats and
  the silk-touch drop.
- `game.world.block_entities` exposes a vanilla `BlockEntity::Spawner` with
  its `next_data()`, `min_spawn_delay`, `max_spawn_delay`, `spawn_count`,
  `max_nearby_entities`, `required_player_range`, `spawn_range` and
  `spawn_delay`; `native_set_block` (API 24) replaces it with our block, which
  gives the in-place conversion and the vanilla silk-touch drop.

## What is not possible

There is no content-mod block replacement for `minecraft:spawner`, so existing
vanilla spawners cannot be re-typed in place by content alone; the port adds
`apothic_spawners:spawner` and converts a vanilla spawner through its
silk-touch drop or a right click with the port's item.

`ignore_conditions`/`ignore_light` cannot be faithful: `native_spawn_mob` and
`native_summon` do not run `SpawnPlacements`/custom spawn-rule checks, so there
is no condition check to skip. `echoing`, the unstable explosion, the
capturing enchantment and the client spin are separate hooks/slices (see
`notes.md`).
