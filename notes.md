# Apothic Spawners — port notes

Upstream: **Apothic Spawners** 2.0.1, `Shadows-of-Fire/Apothic-Spawners`,
MIT, commit `a5401df4a80b833b297c398f88a5718bdd47c02a` (shallow clone in
`ports/_shared/upstream/apothic_spawners/`, deleted after these findings).
Source map row: `apothic_spawners`, content/logic, MIT.

## What upstream does

Apothic Spawners does not add a block: it **replaces vanilla's spawner** at
runtime.

- `mixin/BlocksMixin.java` and `mixin/ItemsMixin.java` substitute
  `ApothSpawnerBlock`/`ApothSpawnerItem` for `Blocks.SPAWNER`/`Items.SPAWNER`.
- `ApothicSpawners.setup` rewrites `BlockEntityType.MOB_SPAWNER`'s factory to
  `ApothSpawnerTile`, so every vanilla spawner block entity becomes the mod's
  subclass of `BaseSpawner`.
- `ApothSpawnerTile` keeps a `Map<SpawnerStat<?>, Object>` of stats, a
  `hasBeenModified` flag and an instability countdown. Its `SpawnerLogicExt`
  overrides `isActivated`, the delay draw, `serverTick` (spawn rules,
  `no_ai`/`silent`/`youthful`/`burning`/`initial_health`/`echoing`) and the
  spawn-position check.
- `SpawnerStats` registers the stats: `min_delay` 200, `max_delay` 800,
  `spawn_count` 4, `max_nearby_entities` 6, `req_player_range` 16,
  `spawn_range` 4, `initial_health` 1.0, `echoing` 0 and the booleans
  `ignore_players`, `ignore_conditions`, `redstone_control`, `ignore_light`,
  `no_ai`, `silent`, `youthful`, `burning`.
- `ASRecipeProvider` gives each stat a right-click modifier item (sugar,
  clock, fermented spider eye, ghast tear, prismarine crystals, piston,
  pointed dripstone, nether star, conduit, comparator, soul lantern, chorus
  fruit, wool, golden dandelion, campfire, echo shard) and an inverse recipe
  with quartz in the offhand.
- `ApothSpawnerBlock.getDrops` drops the spawner itself with its block entity
  data only under silk touch (config `spawnerSilkLevel`, default 1);
  `ApothSpawnerBlock.onBlockExploded` turns an explosion into the unstable
  detonation.
- `ASEvents` adds the capturing enchantment, echoing loot, the no-AI
  "movable" mob rule, spawn-egg blacklist and despawn delay.

## Pin probe (c9d474d)

The pin has no way for a content mod to replace a vanilla block, and
`native_block_entity` is only asked for a block whose vanilla `for_block` is
absent. A mod **can** declare its own block with a block entity
(`native_block_entity` API 15), tick it (`native_block_entity_tick` API 17),
read/write its NBT, spawn mobs (`native_spawn_mob` API 37), read redstone
(`native_neighbor_signal` API 96), hear the break/drop/place hooks (APIs 14,
75) and read/modify a vanilla spawner's in-crate `BlockEntity::Spawner` while
converting it.

So the port is **feasible** as a new block, with the vanilla-spawner bridge
described below. Nothing needed a pin API that is absent.

## The port

- `apothic_spawners:spawner` is a content block on the `minecraft:spawner`
  template (same model, hardness and tool) with a mod block entity. Its NBT
  keeps `mob`, `delay` and every stat.
- The block entity ticks every tick: a player in `player_range` (or
  `ignore_players`) and redstone (`redstone_control`) gate a delay draw from
  `[min_delay, max_delay)`; when it reaches zero the port counts nearby mobs of
  the same kind and spawns `spawn_count` of them in the `spawn_range` box,
  requiring loaded chunks and air for the mob's height.
- Spawned mobs get `no_ai`, `silent`, `youthful` (baby), `burning`
  (`fire_ticks = 32000`) and `initial_health` (fraction of max health).
- A spawn egg right-click sets `mob`; a modifier item changes one stat and is
  consumed (creative keeps it); quartz in the offhand selects the inverse
  change. The table and clamps match `ASRecipeProvider`.
- A silk-touch break drops `apothic_spawners:spawner` with the stats in
  `minecraft:custom_data`; placing it restores them. Breaking a **vanilla**
  spawner with silk touch drops the same item, with the vanilla spawner's mob
  and vanilla delays/counts/ranges read into our stats. Our item used on a
  vanilla spawner also converts it in place.
- The block is in `minecraft:mineable/pickaxe`, so a pickaxe can harvest it.

## Deviations / gaps (recorded)

- **Not a vanilla-spawner override.** Horizon content mods cannot replace
  `minecraft:spawner`; the port adds a block and provides the silk-touch drop
  and in-place conversion bridge. A world's existing vanilla spawners stay
  vanilla until converted.
- **`ignore_conditions` and `ignore_light` are stored and shown but inert.**
  The pin's spawn helpers (`native_spawn_mob`, `native_summon`) do not run
  vanilla `SpawnPlacements`/custom-rule checks, so there is no condition check
  to bypass. The port always requires air for the mob's height, as vanilla's
  `noCollision` does.
- **`echoing` is stored but does not duplicate loot.** Extra death drops need
  a death/loot hook at the moment of death; `native_loot_drops` hears the
  rolled drops but not the mob's spawner tag, and no attachment API exists.
- **No unstable explosion.** `onBlockExploded`/detonation would need an
  explosion hook plus loot-table rolling and a 60-tick countdown; it is a
  separate slice.
- **No capturing enchantment.** Enchantment registration and the drop-egg
  event are not part of this slice.
- **No client spin/display.** The block model renders; the spinning mob in a
  spawner needs a client `native_block_entity_submit` draw and is not ported.
- **No tooltip lines.** Upstream shows stats on the item with Shift; the pin's
  `tooltip` hook is client-side and is not wired in this slice.
- **No advancements/JEI/Jade/TOP integration.** Those upstream files are
  compatibility glue, not gameplay.
- **Drop data uses `minecraft:custom_data`, not `block_entity_data`.** The
  port's own placement hook reads it; this keeps the item readable by the
  content item without constructing a vanilla `block_entity_data` patch.
- The delay draw is `next_int_bound(max - min)` with a span of at least 1, so
  equal bounds spawn immediately after the delay; upstream's `delay` has the
  same `max <= min` branch.

## APIs used

`block_entity` (15), `block_entity_ticks` (15), `block_entity_tick` (17),
`use_item_on` (13), `place_block` (14), `destroy_block` (14),
`loot_drops` (75), plus the helpers `native_spawn_mob` (37),
`native_neighbor_signal` (96), `native_block_entity_sync` (52),
`alive_player_near`, `BlockEntity::Spawner` and `native_set_block` (24).

Skills: superpowers/using-superpowers, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Verification

- Standalone: `cargo test --locked --offline` 9 passed; `cargo clippy
  --all-targets --locked --offline -- -D warnings` clean; `cargo fmt --check`
  clean.
- Official ladder at the pin: `horizon.py stage` exit 0
  (`stage_changed: true`), `check` exit 0 with 0 warnings, `test` exit 0
  (embedded `game::apothic_spawners::tests`: 9 passed, 531 filtered), `build`
  exit 0 (fast profile). Full JSON in `official-ladder.log`.
- `tools/e2e.sh` **PASS**: the spawner spawned 3 baby zombies (health 14
  after the burning flag), the block entity held `min_delay: 190` and all the
  booleans, and the silk-touch drop re-placed with those stats and its
  `minecraft:zombie`.
- `COUNTERFACTUAL=1 tools/e2e.sh` **PASS**: no babies, a full-health adult,
  and the default 200-tick delay, so the scenario is fail-capable.
- Modifier clicks changed the same NBT in an earlier in-game run; the final
  script sets the stats with `data merge` because the control harness's
  held-item sync made repeated clicks flaky. The modifier table itself is
  unit-tested.

See `VALIDATION.md` for the exact commands and outputs.

## Content embedded in the bundle; re-verified in game (2026-11-10)

**Beat: one file per project.** The registry takes one `file` per version, so a
port that ships a `.hmod` *and* a `.hnmod` cannot be listed faithfully. This port
now follows the AE2 pattern proved on `charginggadgets` (PR #526): the built
content mod travels **inside** the bundle at
`mixins/apothic_spawners/data/apothic_spawners-content.hmod`, and `mixins/apothic_spawners/embedded_content.rs`
compiles it in with `horizon_client::native_data!` and injects it at
`content_root` (`target = "horizon_client::game::mods::content_root"`,
`kind = "HEAD"`, `cancellable = true`). The helper writes the file to
`.horizon-cache/apothic_spawners-embedded-content.hmod` once, appends it to the dev-mod list
and returns the merged root; the recursive call stops at its own
`dev.contains(&file)` guard, so the vanilla body runs once. The `.hmod` stays in
`content/` as the build input; `tools/package.py` refuses a stale copy in `data/`.

**Proved with no `--dev-mod`:** the e2e launches the game *without* passing the
content folder, so every content id and every behaviour it asserts comes from the
bundle. `EMBEDDED=1` is the flag; the launch line passes an empty dev-mod list.

| Artifact | Size | SHA-256 | Entries |
|---|---:|---|---:|
| `content/apothic_spawners.hmod` (input) | 1,923 B | `d75e318b9c599fdafe87ed199720b6538f9c2e98acd1072e1acf83c6beac9765` | 8 |
| `apothic_spawners.hnmod` (deliverable, embeds it) | 15,180 B | `1335f8c4d3296ab27500796630ae8bbca987fe78ded8fb8bd455c2ef80d7ae67` | 13 |

E2E (one lease each, `CARGO_INCREMENTAL=0`, shared `1d63e0a5` `horizon-ctl`, the
port's own fast game): default `PASS` + `EXIT:0`; `NEGATIVE=1` `FAIL` + `EXIT:1`.

`python3 ports/tools/check-e2e-logs.py apothic_spawners --strict` → every log carries its
own `PASS`/`FAIL` + `EXIT:` pair. `python3 ports/tools/upstream_ready.py apothic_spawners` →
**READY (exit 0)**.

## Slice 2026-12-18 — SDK-v2 re-cut + the unstable detonation (pin `7ec3f5b`)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. The port is now **one flat SDK-v2 `.hmod`**:
`src/lib.rs` is the one `impl mod_api::Hooks`, `src/spawner.rs` holds the Parts,
`src/runtime.rs` the pure rules, and `assets/`/`data/` the carried content. The
`.hnmod` container and its `mixins/` helpers are retired history (kept on disk).

### What this slice shipped

The **unstable detonation**, upstream's `ApothSpawnerBlock.onBlockExploded` +
`ApothSpawnerTile.detonateUnstable` (read at 2.0.1, commit `a5401df`):

- `explosion_detonate` hears a blast before it breaks blocks. Every
  `apothic_spawners:spawner` in `event.blocks` is taken out of the blast (it keeps
  its block) and its saved `unstable_ticks` starts at 60
  (`ApothSpawnerTile.INSTABILITY_DURATION_TICKS`), unless a countdown already runs
  (upstream's `isUnstable` guard).
- The block entity's tick counts `unstable_ticks` down (60 → 0 → armed `-2`). The
  value is saved, so an unloaded chunk resumes the countdown instead of losing it.
- `level_tick_post` detonates an armed spawner outside the ticking block entity's
  borrow: remove the block, `level.explode` at radius 8 (`BLOCK` interaction),
  spawn the 12-mob cluster of the contained mob with upstream's offsets, then
  roll `apothic_spawners:gameplay/unstable_spawner` and scatter each stack with
  upstream's 2-block scatter, `0.2 + rand * 0.3` upward motion and 10-tick pickup
  delay.
- The pure state machine (`began_instability`, `unstable_tick`) is in
  `runtime.rs` with its unit test; the 61 counting ticks (60 decrements then the
  detonation on the armed tick) match upstream's `unstableTicks-- == 0`.

The carried unstable loot table is upstream's own (`minecraft:chest`, 48–64
`minecraft:iron_chain`, sequence `apothic_spawners:gameplay/unstable_spawner`).

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Spawner block + block entity: delay draw, spawn loop, stat gates, nearby cap, spawn-area check | tested — unit tests + e2e (`a fast countdown spawns the configured mobs`, phase 3) |
| Spawn egg sets the mob | tested — e2e (`a spawn egg sets the mob`) |
| 16 modifier items + quartz inverses + clamps | tested — runtime unit tests (forward/inverse/clamp/wool); in-game clicks were flaky at the old pin and the e2e sets stats with `/data merge`, so no click phase here |
| Silk-touch drop keeps mob + stats; placing restores them | tested — e2e (`a silk-touch pickaxe drops the spawner with its stats`) |
| Vanilla-spawner bridge (silk-touch drop of a vanilla spawner, in-place conversion) | tested in the earlier slice at the retired pin; carried, no phase in this run |
| Mobs spawn with NoAI / silent / baby / burning / initial health | tested — e2e (`baby zombies`, `baby zombie health`), unit tests |
| Unstable detonation: spare, countdown, radius-8 blast, 12-mob cluster, loot roll | tested — e2e (`NEW: an explosion makes the spawner unstable, then it detonates`) + inverted `SELFTEST` leg + unit test |
| Echoing extra loot | not ported — needs a death/loot hook that knows the spawner tag (no attachment API) |
| Capturing enchantment / spawn-egg capture | not ported — enchantment registration + drop-egg event outside this package's slice |
| Client spin/display of the contained mob | not ported — needs a client `native_block_entity_submit` draw |
| Tooltip lines (Shift stats) | not ported — client `tooltip` hook not wired |
| Advancements / JEI / Jade / TOP | not ported — compatibility glue, not gameplay |
| `ignore_conditions` / `ignore_light` | not ported (stored, inert) — the pin's spawn helpers run no `SpawnPlacements`/custom-rule checks to bypass |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50224902185):** with the two pure instability functions stubbed,
  `cargo test` failed on exactly the new test:
  `runtime::tests::a_blown_up_spawner_counts_sixty_ticks_then_detonates_once`
  (15 tests: 14 passed, 1 failed); the e2e job was skipped by the `needs: ladder` gate.
- **Green (run 50229666552):** ladder `fmt EXIT:0`, `cargo test EXIT:0` (15 passed),
  `clippy EXIT:0` (0 warnings), package build x2 byte-identical, `cargo horizon-mod
  check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job `PASS` + `EXIT:0`; inverted
  `SELFTEST` leg `(selftest, must fail) …` + `EXIT:1`.
- In-game assertions from that run (parsed values in `e2e-human.log`): the TNT blast
  left the spawner standing with `unstable_ticks: 45`; the detonation removed it,
  destroyed the witness at `-10 100 0` and left the one at `-13 100 0`; the player
  collected **63 iron chains**; the cluster spawned **12 zombies**.
- Package: `apothic_spawners.hmod` **29,459 B**, sha256
  `3c83188c072dcb865022fd99e0298b3fa954aed246eff5ba84bd4ebb56c120ab` (hosted
  `BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The old
  content-only input `content/apothic_spawners.hmod` (1,923 B,
  `d75e318b…9765`) is unchanged.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: headless (the harness launches horizon-client with --headless and has no --offscreen or ctl screenshot path), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend; a sengi dispatch was queued 2h and cancelled before it ran); single backend evidence: GitHub ran the pipeline

### Gaps after this slice

- Vanilla-spawner bridge and modifier-item clicks are carried but not re-proven at this pin.
- `echoing`, capturing, the client spin, tooltips and compat glue remain as listed above.
- The detonation's explosion is not suppressed for other spawners it destroys: a second
  unstable spawner inside the blast is spared and armed too (upstream's per-block
  `onBlockExploded` would do the same), so a chain reaction is possible by design.
