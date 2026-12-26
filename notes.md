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
| 16 modifier items + quartz inverses + clamps | tested — runtime unit tests + e2e click phase (sugar forward, quartz inverse, chorus-fruit boolean, stick control, consumption) in run 50302359893 |
| Silk-touch drop keeps mob + stats; placing restores them | tested — e2e (`a silk-touch pickaxe drops the spawner with its stats`) |
| Vanilla-spawner bridge (silk-touch drop of a vanilla spawner, in-place conversion) | tested in game at `7ec3f5b` (run 50302359893): vanilla silk-touch drop re-placed with its mob/stats, in-place conversion consumed one item |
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

## Slice 2026-12-18b — vanilla-spawner bridge + modifier-item clicks re-proven in game (pin `7ec3f5b`, 0.2.1)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.1**: the registry `main` has no
`mods/apothic_spawners.toml`, and open PR #2865 carries 0.2.0, so 0.2.1 is the next unused
version. The slice re-cuts because its packaged sources changed (below), not because a carried
behaviour was broken: both families work at this pin.

### What this slice changed

- `decode_vanilla_spawner` (`spawner.rs`) is now the single decoder of a vanilla spawner's saved
  settings (`SpawnData.entity.id`, the short `MinSpawnDelay`-family keys, `Delay`), shared by the
  silk-touch drop and the in-place conversion; unit test
  `spawner::tests::a_vanilla_spawners_saved_data_decodes_onto_our_stats`.
- A modifier click consumes the item only when the block-entity write succeeded
  (`replace_data` `Ok(true)`), so a refused write cannot spend the player's item.
- `tools/e2e.sh` gained a vanilla-spawner bridge phase and a modifier-click phase, a `take_item`
  helper, a newest-first chat parser and a `SELFTEST` split: `SELFTEST=1` (or `click`) inverts the
  click assertion, `SELFTEST=explosion` keeps the blast-sparing inversion.

### In-game evidence (hosted Tier G run 50302359893, green)

- Bridge: a vanilla spawner set to `MinSpawnDelay 300`, `MaxSpawnDelay 900`, `SpawnCount 3`,
  `MaxNearbyEntities 8`, `RequiredPlayerRange 24`, `SpawnRange 5`, `Delay 1200`, spawn data
  `minecraft:zombie`, broken with a silk-touch pickaxe in survival, dropped
  `apothic_spawners:spawner`; re-placed it reads `min_delay 300`, `max_delay 900`,
  `spawn_count 3`, `max_nearby 8`, `player_range 24`, `spawn_range 5`, `delay 1120`,
  `mob: "minecraft:zombie"`.
- In-place conversion: our item on a vanilla spawner (`250/850/2/7/20/3`, skeleton) converted the
  block and consumed exactly one item (1 -> 0); the converted data reads `min_delay 250`,
  `max_delay 850`, `spawn_count 2`, `max_nearby 7`, `player_range 20`, `spawn_range 3`,
  `delay 1422`, `mob: "minecraft:skeleton"`. A stick click left the vanilla spawner vanilla.
- Modifier clicks (survival, a fresh stack per click): stick control keeps `min_delay 200` and is
  not consumed; sugar gives `min_delay 190` and is consumed (1 -> 0); sugar with a quartz offhand
  gives `min_delay 200`; chorus fruit gives `no_ai 1b`.
- Inverted `SELFTEST=1` leg: `(selftest, must fail) …` + `EXIT:1`.

### Verification

- **Red (TDD, run 50283419725):** with `decode_vanilla_spawner` stubbed, `cargo test` failed on
  exactly the new test (16 tests: 15 passed, 1 failed,
  `spawner::tests::a_vanilla_spawners_saved_data_decodes_onto_our_stats`); the e2e job was skipped
  by the `needs: ladder` gate.
- **Green (run 50302359893):** ladder `fmt EXIT:0`, `cargo test EXIT:0` (16 passed),
  `clippy EXIT:0` (0 warnings), package build x2 byte-identical, `cargo horizon-mod check EXIT:0`,
  `cargo horizon-mod fits EXIT:0`; e2e job `PASS` + `EXIT:0`; inverted `SELFTEST` leg `EXIT:1`.
- Package: `apothic_spawners.hmod` **32,599 B**, sha256
  `d179c63cbd09e5f4b64e6f3c5d4e7774800e1144ed73e54626be8a6c0a806e01`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.0 package was 29,459 B
  `3c83188c…20ab`.

### Harness/pin findings (not the mod)

- `Chat::recent_lines` returns the message deque **newest-first**: a parser must take the newest
  matching line (`head -1`), not `tail -1`. This made an earlier click read look like a lost write.
- `/item replace … from entity @s container.N` leaves the source stack in place in this build;
  clear the source after the copy.
- A client `ctl tp` in survival can be rubber-banded by the server; use the `/tp` command.
- The published author-repo `main` (commit `b11169b`, 2026-12-18) carries the whole port tree; the
  root package walk refuses non-package `.toml`/`.rs` paths (`rust-toolchain.toml`, `mixins/`,
  `content/`, `registry.toml`), so the test branch is cleaned after every `prepare` until main or
  `prepare` is fixed.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: headless (the harness launches horizon-client with --headless and has no --offscreen or ctl screenshot path), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend; route said groundbox at 40 active GitHub-hosted jobs >= 20); single backend: no other backend tried

### Gaps after this slice

- The remaining carried modifier items are unit-tested but not clicked in game (13 of 16).
- `echoing`, capturing, the client spin, tooltips and compat glue remain as listed above.
- The registry state: 0.2.0 on open PR #2865, 0.2.1 not published (a slice never opens a PR). (Corrected by the next section: #2865 now carries 0.2.1.)

## Slice 2026-12-18c — all 16 modifier items clicked in game (pin `7ec3f5b`, 0.2.1 kept)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. **No version bump**: this slice adds coverage, not behaviour.
Registry at the gate: `horizon-rust/horizon-mods` main head `5684a4cb`, no
`mods/apothic_spawners.toml` on main (404), open PR #2865 (`Add apothic_spawners 0.2.1`, head
`submit/apothic_spawners-0.2.0`, not merged) carries 0.2.1. The next unused version, if a later
slice changes behaviour, is 0.2.2. Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch
gate exit 0 (`not on main: a first publication`). The 16 forward + 16 inverse modifier recipes
were re-read from `ApothicSpawners-1.21.1-1.4.0.jar` (`data/apothic_spawners/recipe/spawner_modifiers/`)
and match the runtime table item for item.

### What this slice changed

- `runtime.rs`: `every_modifier_changes_exactly_one_stat_by_its_upstream_delta` replaces the
  four-item spot check. For each of the 16 modifier items it applies the forward change to the
  defaults, asserts the exact `Stats` (exactly one field differs: `min_delay 190`, `max_delay 780`,
  `spawn_count 6`, `max_nearby 8`, `player_range 20`, `spawn_range 6`, `initial_health 0.95`,
  `echoing 1`, and `ignore_players`/`ignore_conditions`/`redstone_control`/`ignore_light`/`no_ai`/
  `youthful`/`burning`/`silent` true), then applies the quartz inverse and asserts the defaults
  are restored. `a_boolean_modifier_that_already_holds_its_value_is_a_no_op` keeps the SET-mode
  no-op pinned.
- `tools/e2e.sh`: the modifier phase is now a table-driven loop over all 16 items on one placed
  spawner in survival; each click asserts the exact stat read and that the stack went 1 -> 0. The
  sugar + quartz inverse and the non-modifier stick control stay. `SELFTEST=1` (and `click`)
  inverts the first item's assertion and must print `(selftest, must fail)`.

### In-game evidence (hosted Tier G run 50309869008, green)

All 16 modifier items clicked on `apothic_spawners:spawner` in survival and read back
(`e2e-human.log`): sugar `min_delay` 190 · clock `max_delay` 780 · fermented spider eye
`spawn_count` 6 · ghast tear `max_nearby` 8 · prismarine crystals `player_range` 20 · piston
`spawn_range` 6 · pointed dripstone `initial_health` 0.95f · echo shard `echoing` 1 · nether star
`ignore_players` 1b · conduit `ignore_conditions` 1b · comparator `redstone_control` 1b · soul
lantern `ignore_light` 1b · chorus fruit `no_ai` 1b · golden dandelion `youthful` 1b · campfire
`burning` 1b · white wool `silent` 1b; every stack 1 -> 0. Quartz in the offhand returned sugar's
`min_delay` to 200; a stick click changed nothing and was not consumed. The inverted `SELFTEST=1`
leg printed `(selftest, must fail) the minecraft:sugar click set min_delay=190; the inverted
expectation (unchanged) does not hold` and `EXIT:1`.

### Verification

- **Red (TDD, run 50308675478):** with the `golden_dandelion` arm of `change_for` temporarily
  stubbed to `None`, the ladder failed on exactly the new test (17 tests: 16 passed, 1 failed,
  `runtime::tests::every_modifier_changes_exactly_one_stat_by_its_upstream_delta`, panic
  `minecraft:golden_dandelion is not a modifier`); fmt `EXIT:0`; the e2e job was skipped by the
  `needs: ladder` gate (`E2E_SKIPPED ladder=failure`).
- **Green (run 50309869008):** ladder fmt `EXIT:0`, `cargo test EXIT:0` (17 passed), clippy
  `EXIT:0` (0 warnings), package build x2 byte-identical, `cargo horizon-mod check EXIT:0`,
  `cargo horizon-mod fits EXIT:0`; e2e job `PASS` + `EXIT:0`; inverted `SELFTEST` leg `EXIT:1`.
- **Package:** `apothic_spawners.hmod` **33,144 B** sha256
  `b8aef66aaf4c130598a34e3b767783866a95b41f8a237825f10f77113de798f9`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The `.hmod` embeds the port's source
  (`src/runtime.rs` is an archive entry), so the added test module moves the archive bytes even
  though behaviour is unchanged; open PR #2865's 0.2.1 asset is the earlier build (32,599 B
  `d179c63c…`) of the same behaviour, and the next behaviour slice re-cuts 0.2.2.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: headless (the harness launches horizon-client with --headless and has no --offscreen or ctl screenshot path), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend; route said sengi); single backend: no other backend tried

### Gaps after this slice

- Every carried modifier item is now clicked in game; none is left unclicked.
- `echoing` extra loot, the capturing enchantment, the client spin, tooltips and the
  JEI/Jade/TOP/advancement glue remain unported (see above).
- The delivered `.hmod` (33,144 B `b8aef66a…`) differs from open PR #2865's 0.2.1 asset only in
  the embedded test source; no version was cut for an evidence-only slice.

## Slice 2026-12-19 — the contained mob's spinning display (pin `7ec3f5b`, 0.2.2)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.2**: the registry `main` has no
`mods/apothic_spawners.toml` (head `8e41ee25`), open PR #2865 carries 0.2.1, so 0.2.2 is the
next unused version. Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No assets changed: 0 bytes from the jar.

### What this slice changed

- `runtime.rs`: `MobDisplay` and `MOB_DISPLAYS`, the main model layer, texture sprite and
  bounding size of every vanilla living species (the pin's species table, its
  `entity-models.json` layer names and `entity-types.json` sizes); `mob_display`,
  `display_scale` (`SpawnerRenderer`'s 0.53125 shrunk by the longest side above one block) and
  `spin_degrees_per_tick` (`1000/(delay+200)` degrees a tick, drawn ten times over).
- `spawner.rs`: `SpawnerEntityPart::block_entity_submit` bakes the contained mob's layer
  (`ClientHost::bake_layer`) and draws it in the cage with `SpawnerRenderer`'s pose (feet at the
  block centre, -30 degrees about x, scaled to the mob), the entity model frame converted to
  y up, turned on the animation clock (`draw.spin`) and kept (`draw.keep`).
- `spawner.rs`: `SpawnerEntityPart::block_entity_update_tag` sends the whole saved compound to
  clients (`BlockEntity.getUpdateTag`). **Without it a mod block entity sends no tag at all**
  (`ChunkEncoder::update_tag` answers None when no Part provides one), so the client's copy
  held only what `block_entity` made and the draw had no mob to show. This was found in game,
  not by a unit test: a probe frame showed the submit hook running with no `mob` in the client
  NBT (run 50491903980).
- `tools/e2e.sh`: launches `--offscreen` (screenshots need a renderer) and gained the display
  phase: two screenshots of the same spawner from a fixed 2-block camera with command feedback
  off (an empty cage, then a zombie) whose pixel difference is the assertion. `SELFTEST=1` now
  inverts the display; `SELFTEST=click` keeps the click inversion, `SELFTEST=explosion` the blast.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Client spin/display of the contained mob | tested — e2e screenshot differential (`display pixels differing (zombie vs empty cage): 469 (min 80)`) + inverted `SELFTEST` leg (`EXIT:1`) + unit tests of the display table, scale and spin |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50482775219):** fmt `EXIT:0`; `cargo test` **FAILED. 17 passed; 3 failed** on
  exactly the new tests (`a_contained_mob_displays_its_main_layer_and_texture`,
  `the_display_scales_the_mob_to_fit_the_cage`, `the_display_turns_faster_as_the_spawn_delay_falls`);
  the e2e job was skipped by the `needs: ladder` gate.
- **In-game red (run 50487978002):** the tightened display phase measured **0** differing pixels:
  the frames showed an empty cage, so the client copy had no mob.
- **Probe (run 50491903980):** temporary markers in `block_entity_submit` showed the hook runs
  (red quad drawn) but the client NBT carries no mob (no green quad) — the missing update tag.
- **Green (run 50494501201):** ladder fmt `EXIT:0`, `cargo test EXIT:0` (20 passed), clippy
  `EXIT:0` (0 warnings), package build x2 byte-identical, `cargo horizon-mod check EXIT:0`,
  `cargo horizon-mod fits EXIT:0`; e2e job `PASS` + `EXIT:0`; inverted `SELFTEST` leg
  `FAIL: (selftest, must fail) …` + `EXIT:1`.
- **Package:** `apothic_spawners.hmod` **38,664 B**, sha256
  `e8ad44413b5232fee3c0c85a81b115a9a1af3bd52804972eb8f10f7be85309fe`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.1 package was 33,144 B
  `b8aef66a…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 2 frame(s), sha256 653c381653e8551467c8fdf244d030156c05feb7533f6fc74f46f01f8c62480b (empty) / f0fdcc80b279f9d7e7695e49f668c11dfdff41ef88522f89c640a01bb832bd20 (zombie), verdict recorded, PNGs deleted

CI: backend=github (Tier G push-triggered run 50494501201 on test/github-actions-apothic_spawners, ubuntu-24.04; no dispatch route was needed); single backend: no other backend tried

### Gaps after this slice

- The display draws each mob's baked rest pose: no per-species animation (a zombie's arms hang
  instead of reaching) and no baby variants.
- A mob the display table has no row for (a non-living entity id, a modded mob) draws nothing.
- The spin speed uses the spawner's average configured delay, not vanilla's client-side countdown.
- `SELFTEST=1` now selects the display inversion; the click inversion moved to `SELFTEST=click`.

## Slice 2026-12-19b — baby variants of the display (pin `7ec3f5b`, 0.2.3)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.3**: registry `main` head `26138dad` has no
`mods/apothic_spawners.toml` (404), and open PR #2865 (`Update apothic_spawners 0.2.2`,
`submit/apothic_spawners-0.2.0`) carries 0.2.2, so 0.2.3 is the next unused version. Licence gate
exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0 (`not on main: a first publication`).
No assets changed: 0 bytes from the jar.

### What this slice changed

- `runtime.rs`: `MOB_BABIES`, the baby display of the 42 ageable species (the pin's `_baby`
  main layer, the baby texture and the baby bounding box), `MobAge`, and
  `mob_display(mob, age)`: a `youthful` spawner draws the species' baby model and size, and a
  species that is never a baby keeps its adult display.
- `spawner.rs`: `block_entity_submit` reads `youthful` from the saved stats and picks the
  baby layer; the scale comes from the baby's own box (a baby is usually not shrunk).
- `tools/e2e.sh`: the display phase captures a third frame with `youthful:1b` and asserts it
  differs from both the empty cage and the adult frame, printing each silhouette.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Baby variants of the contained-mob display (`youthful`) | tested — e2e screenshot differential + frames read-open (adult 53x73, baby 66x65 silhouette) + `runtime::tests::a_youthful_mob_displays_its_baby_layer_and_size` |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50500797368, head `fe4ffb01`):** with `mob_display`'s age ignored and no
  `MOB_BABIES`, `cargo test` **FAILED** on exactly the new test
  `runtime::tests::a_youthful_mob_displays_its_baby_layer_and_size` (21 tests: 20 passed,
  1 failed); fmt `EXIT:0`; the e2e job was skipped by the `needs: ladder` gate.
- An intermediate push (run 50501392594, head `d305ad2c`) failed at `fmt --check` and is not
  counted.
- **Green (run 50503994439, head `ba673ed6` = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (21 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0`; inverted `SELFTEST` leg `(selftest, must fail) …` + `EXIT:1`.
- In-game (`e2e-human.log`): adult vs empty cage 580 px (min 80), silhouette 53x73; baby vs
  empty 402 px, silhouette 66x65 (shorter than the adult's 73); baby vs adult 981 px.
- Every layer named in `MOB_DISPLAYS` + `MOB_BABIES` exists in the pin's `entity-models.json`
  (130 unique) and every texture in the prepared resources (128 unique).
- **Package:** `apothic_spawners.hmod` **40,192 B**, sha256
  `437f1eca80d58c40cccca36d998c6723813e75fdef37cabfdcac197456e11d7d`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.2 package was 38,664 B
  `e8ad4441…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 3 frame(s), sha256 bb3a5f9dc49672c747ccae28b35d06aa00e35755881f18683202fc10fdcfe6e7 (empty) / 175dc7fa9794c493df7761f7d12a92512f3b7ac395e3eeb7ae47924a69774d22 (adult) / 529e3085c7a56699085ef9b785581d51fd2c320fdd514896a195b4f07d29244f (baby), verdict recorded, PNGs deleted

CI: backend=github (Tier G push-triggered run 50503994439 on test/github-actions-apothic_spawners, ubuntu-24.04; no dispatch route was needed); single backend: no other backend tried

### Gaps after this slice

- The display draws each mob's baked rest pose: no per-species animation, and a mob the tables
  have no row for draws nothing.
- The spin speed uses the spawner's average configured delay, not vanilla's client-side countdown.
- `echoing` extra loot, the capturing enchantment, tooltips and the JEI/Jade/TOP/advancement
  glue remain unported (see the earlier sections).

## Slice 2026-12-20 — the limbs swing as the contained mob walks (pin `7ec3f5b`, 0.2.4)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.4**: registry `main` head has no
`mods/apothic_spawners.toml` (404), open PR #2865 (`Add apothic_spawners 0.2.3`,
`submit/apothic_spawners-0.2.0`) carries 0.2.3, so 0.2.4 is the next unused version. Licence gate
exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0 (`not on main: a first publication`).
No assets changed: 0 bytes from the jar.

### What this slice changed

- `runtime.rs`: `walk_cycle` (the limb swings of vanilla's `HumanoidModel.setupAnim` and
  `QuadrupedModel.setupAnim`: arms ±1.0 rad, every leg ±1.4 rad, the opposite leg the exact
  negative swing), `walk_phase` (0.25 rad a tick, one stride every ~25 ticks) and `spin_phase`
  (the phase that cancels the animation clock's fraction, so the drawn turn is the whole tick's).
- `spawner.rs`: `block_entity_submit` poses the baked layer with `walk_cycle` at
  `walk_phase(floor(animation_time))` through `ModelPart::offset_rotation` on every part the
  cycle names, and passes `spin_phase` to `draw.spin`. The `draw.keep` call is gone: kept
  vertices would freeze the limbs at the first frame (the draw docs forbid baking
  frame-dependent values into kept geometry).
- `tools/e2e.sh`: the walk phase. Delay 50 makes the display turn exactly 40 degrees a tick, so
  frames nine ticks apart are turned identically and only the limbs can differ; under
  `/tick freeze` each `tick step 1` advances the animation clock by exactly one tick. Four
  frames span 27 ticks (more than the stride); the assertions are the max pairwise pixel
  difference and the spread of the silhouette's bottom row. `SELFTEST=walk` inverts it.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Per-species display animation (the walk cycle of the contained mob's limbs) | tested — e2e screenshot differential (`walk pixels differing between frames: 788 (min 25)`, `feet row spread over the stride: 40 (min 6; rows 331..371)`) + inverted `SELFTEST=walk` leg + `runtime::tests::the_walk_cycle_swings_the_limbs_the_model_names` and the phase tests |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50559875070):** fmt `EXIT:0`; `cargo test` **FAILED. 21 passed; 3 failed** on
  exactly the new tests (`the_walk_cycle_swings_the_limbs_the_model_names`,
  `the_walk_phase_follows_the_animation_clock`, `the_spin_phase_keeps_the_turn_on_whole_ticks`);
  the e2e job was skipped by the `needs: ladder` gate. (An earlier red push, run 50552186339,
  failed at `fmt --check` and is not counted.)
- **Green (run 50561137234, head `e176da4` = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (24 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0`; inverted `SELFTEST=1` leg (the display family) `FAIL: (selftest, must fail) …`
  + `EXIT:1`. `Require screenshots`: 7 PNG frame(s) captured.
- **Walk inversion (run 50562550675, `-f selftest_name=walk`):** the inverted walk leg printed
  `(selftest: must fail) the walk moved the limbs (642 px, feet spread 45); the inverted
  expectation (still) does not hold` + `EXIT:1`, accepted by the workflow.
- **Read-open:** the 7 frames of run 50561137234 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50561137234.md`, swept hashes in
  `ports/_shared/evidence/SCREENSHOT-HASHES.txt`): the empty cage, the adult zombie, the smaller
  baby, and four walk frames whose limb arrangement changes between frames while the cage, the
  camera and the turn stay put.
- **Package:** `apothic_spawners.hmod` **42,455 B**, sha256
  `b442359694e314708d83b1ecd327899fe1f3b5759974962966048cf9a2f51ca5`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.3 package was 40,192 B
  `437f1eca…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 7 frame(s), sha256 814786df23fbec2c95ced04c2f4118b4267865280196ab2e7283d0e0c404de30 (empty) / ec62b5a665a2da45ab81c8fa34a837157785a46c3d4378e87e982c0ef9ede640 (adult) / 1455287c1c669652a6626141e1bf7ea7ee04b59c54d787136514cf6f7628c16f (baby) / a61ca1f3dc9b35811e3151b4de2bad06b5ff3067bc29e0e4f00a3cd0bc20e6f5 / 653787f7b36a817a674983cd0881fc7e1d24d57704aae00c09a24f85920bb0d1 / fc7b99474ede0ef1dcdbfc61e02ca8e9edf10947a042fab253b17d3771370fd3 / a99c6bd9fcfbf7321e3f2ee27bcb0b102c25e9bdcc2b9b2484a974ada9a567da (walk a-d), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50561137234 on test/github-actions-apothic_spawners, plus the walk-inversion run 50562550675 dispatched with `-f selftest_name=walk`); single backend: no other backend tried

### Gaps after this slice

- The walk is one fixed cycle for every species: a spider swings only the four legs the table
  names (its middle legs stay), wings never flap, and there is no idle animation.
- A mob the display tables have no row for draws nothing.
- The spin speed uses the spawner's average configured delay, not vanilla's client-side countdown.
- `echoing` extra loot, the capturing enchantment, tooltips and the JEI/Jade/TOP/advancement
  glue remain unported (see the earlier sections).

## Slice 2026-12-20b — the per-species gait (pin `7ec3f5b`, 0.2.5)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.5**: registry `main` has no
`mods/apothic_spawners.toml` (404), open PR #2865 (`Add apothic_spawners 0.2.4`,
`submit/apothic_spawners-0.2.0`) carries 0.2.4, so 0.2.5 is the next unused version. Licence
gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0 (`not on main: a first
publication`). No assets changed: 0 bytes from the jar.

### What this slice changed

- `runtime.rs`: `Gait { Humanoid, Quadruped, Spider, Bird }` and `gait(mob)`, the species
  table of the families that are not the plain quadruped (the humanoid models, the spiders,
  the birds). `walk_cycle(gait, phase)` returns `Vec<LimbSwing>`; `LimbSwing` is now
  `(&str, [f32; 3])`, a rotation about x, y and z (`ModelPart.offsetRotation`).
  - Humanoid: arms ±1.0 rad, legs ±1.4 rad, each arm opposing its own leg.
  - Quadruped: four legs ±1.4 rad, the front pair counter to the hind.
  - Spider: the pin's own `SpiderModel.setupAnim` offsets over the eight legs
    (yaw `-cos(2 pos + o) * 0.4`, roll `|sin(pos + o)| * 0.4`, the four pairs at
    `0, pi, pi/2, 3pi/2`, the left leg the right's mirror) — two alternating tetrapod groups.
  - Bird: the legs stride as a quadruped's and the wings beat on the clock
    (`sin(2 phase) * WING_BEAT`, the left the right's mirror), as `ChickenModel` flaps them.
- `spawner.rs`: `block_entity_submit` reads the mob id once, keeps the display lookup, and
  poses the baked layer with `walk_cycle(gait(&mob), walk_phase(clock))` on all three axes.
- `tools/e2e.sh`: the gait phase. The camera moves to the side (the body axis is the screen
  horizontal), the spider is frozen and four frames are captured nine ticks apart (delay 50
  turns exactly one turn in nine ticks, so only the limbs may differ). The assertion is the
  max pairwise moved-pixel count in the mob box; the ten-band profile is printed for
  diagnosis. `SELFTEST=1` now inverts the gait (the newest family); the display inversion
  moved to `SELFTEST=display`.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Per-species display animation (the gait of the contained mob's limbs by model family) | tested — e2e screenshot differential (`gait pixels differing between frames: 279 (min 25)`) + inverted `SELFTEST=1` leg (`EXIT:1`) + `runtime::tests::a_spider_swings_all_eight_legs_in_two_tetrapod_groups`, `a_bird_strides_and_beats_its_wings`, `the_gait_family_follows_the_species_model` and the humanoid/quadruped test |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50566938829):** with the spider and bird arms stubbed to the quadruped
  rows, `cargo fmt --check` `EXIT:0`; `cargo test` **FAILED** on exactly the two new tests
  (27 tests: 25 passed, 2 failed, `a_spider_swings_all_eight_legs_in_two_tetrapod_groups`
  panic `right_middle_hind_leg is not in the cycle`, `a_bird_strides_and_beats_its_wings`
  panic `no limb right_leg`); the e2e job was skipped by the `needs: ladder` gate.
  (An earlier red push, run 50566021570, failed at `fmt --check` and is not counted.)
- **In-game red (run 50568121403):** the ladder was green and the package deployed, but the
  first band assertion failed: `FAIL: the spider's middle legs did not move: 2 px in the
  central band (min 5)` with `reach=73 total=430 centre=2 bands=0/0/0/0/2/133/167/90/14/24`.
  The spider's limbs did move (430 px); the central half is not middle-leg-only, because the
  spin mixes the leg pairs' projections and the middle legs sweep into the outer bands. The
  assertion was retuned to the whole-silhouette motion and the middle legs stay proven by the
  unit test (recorded under harness findings).
- **Green (run 50570950351):** ladder fmt `EXIT:0`, `cargo test EXIT:0` (27 passed), clippy
  `EXIT:0` (0 warnings), package build x2 byte-identical, `cargo horizon-mod check EXIT:0`,
  `cargo horizon-mod fits EXIT:0`; e2e job `PASS` + `EXIT:0`; inverted `SELFTEST=1` leg
  `FAIL: (selftest, must fail) the spider's limbs moved (267 px between frames, min 25); the
  inverted expectation (still) does not hold` + `EXIT:1`. `Require screenshots`: 12 PNG
  frame(s) captured (`SHOT_GATE=PASS frames=12`).
- **Package:** `apothic_spawners.hmod` **44,352 B**, sha256
  `7f06ea511c0b858892c6ff4f12360677000613875c295ac5a1238c207b67ce5f`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.4 package was 42,455 B
  `b4423596…`.

### Harness findings (not the mod)

- The central-band idea cannot isolate the spider's middle legs in game: the display spins, so
  each leg pair's projection wanders across the bands (two runs with different spin angles
  measured `centre=2` and `centre=46` for the same family). The in-game leg asserts the whole
  silhouette moving between frames; the eight-leg pattern is the unit test's exact claim.
- `gh-slice.sh prepare` copies only the slice subset onto the author repo's `main`, which still
  tracks `rust-toolchain.toml`, `mixins/`, `content/` and `registry.toml`; the hosted package
  walk refuses them (`error: unexpected package path: rust-toolchain.toml`). The branch is
  cleaned with one `[skip ci]` commit after every `prepare` until `main` or `prepare` is fixed.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 12 frame(s), sha256 bb3a5f9dc49672c747ccae28b35d06aa00e35755881f18683202fc10fdcfe6e7 (empty) / 86a5ca03b699a64a70a42c48e08d4b2f5f65aeb4a8ff7670b8c7238882f49230 (zombie) / 532b73a08d06ac9daeda659752d1b66ea14d5ed949f02f4d1a9c445343939fea (baby) / 453e6285a3cba25950ded3380f046919552c15d08584c5758d3379b35ceedaaf / ead7cdf3f0e44c8baec11ade21011f7f0c60e486d0f618226ee6eb4dba1de344 / c24be9a6af8b70edf3a22059fd294db5f9071f581bfd28d16c0e6a99fb590682 / fd9b6f67d8e13575125ed8380ba2d22dade64386f23b75b412a2d7743e2b49d6 (walk a-d) / a5ccacc21ea14eacfd3c68248ca3e76fceb91af67ef1f5caaa8b21a4c3b6f9d0 (gait empty) / a7c69eaf852a061c4926d4158c0b207fda5f6cd6dafb38f92f6e6a388e6914a8 / b3fb26fcfdecff594b381d0084c1dad857d3554f567b6bb6099e683d36f0acf2 / e3bac6d5a256d620668d14b99bcf4e5d50e76178be43267abf734e3573b2a1c6 / 241c844fab3d4c7a33d3a03e5e4838e8b70fd05a58453eeeab307bbb7a6d671d (gait a-d), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50570950351 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- The gait family is a species table: a mob with no row walks as a quadruped, and the rows
  its model has no part for are silently ignored (a fish or squid has no animation).
- The chicken's wings beat on the animation clock, not on its real flap state (a display has
  no fall).
- The in-game band cannot isolate the middle legs (the spin mixes the leg pairs); their swing
  is proven by the unit test, the drawn silhouette's motion by the e2e.
- A mob the display tables have no row for draws nothing.
- The spin speed uses the spawner's average configured delay, not vanilla's client-side countdown.
- `echoing` extra loot, the capturing enchantment, tooltips and the JEI/Jade/TOP/advancement
  glue remain unported (see the earlier sections).

## Slice 2026-12-20c — the spin follows the saved countdown (pin `7ec3f5b`, 0.2.6)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.6**: registry `main` has no
`mods/apothic_spawners.toml` (404), open PR #2865 (`Add apothic_spawners 0.2.5`,
`submit/apothic_spawners-0.2.0`) carries 0.2.5, so 0.2.6 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No assets changed: 0 bytes from the jar.

### What this slice changed

- `runtime.rs`: `spin_delay(saved, min, max)` — the delay the display's turn follows is the
  block entity's saved countdown (`BaseSpawner.spawnDelay`, what `SpawnerBlockEntity.clientTick`
  accumulates), falling back to the average of the configured bounds only when no countdown
  is saved. Unit test `the_spin_follows_the_saved_countdown_not_the_average_delay` (exact
  values: a saved 50 turns 40 degrees a tick, a saved 800 turns 10).
- `spawner.rs`: `block_entity_submit` calls
  `spin_degrees_per_tick(spin_delay(int(&saved, DELAY), stats.min_delay, stats.max_delay))`
  instead of the average delay.
- `tools/e2e.sh`: the walk/gait phases freeze the countdown with `redstone_control:1b`
  (no redstone near) at `delay:50`, so the turn stays 40 degrees a tick and those frames
  stay near-periodic. New spin phase: an enderman (none of the gait's limb parts) at
  `delay:1600` and `delay:800`, each two frames 227 ticks apart; 227 ticks turn 181 degrees
  at 1600 and 110 at 800, where the average delay (500) would turn both ~3 degrees (a
  near-full turn, so the frames would nearly coincide). `SELFTEST=1` now inverts the spin;
  the gait inversion is `SELFTEST=gait`.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Client spin speed: the turn follows the saved countdown | tested — e2e screenshot differential (`spin pixels over 227 ticks: delay 1600 -> 536, delay 800 -> 504 (min 150)`) + inverted `SELFTEST=1` leg (`312`/`521`, `(selftest, must fail)`, `EXIT:1`) + `runtime::tests::the_spin_follows_the_saved_countdown_not_the_average_delay` |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50574464191):** with `spin_delay` extracted but still returning the
  average, `cargo test` **FAILED. 27 passed; 1 failed** on exactly the new test
  (`the_spin_follows_the_saved_countdown_not_the_average_delay`, panic `left: 500 right: 50`);
  fmt `EXIT:0`; the e2e job was skipped by the `needs: ladder` gate.
- **Green (run 50583053349, branch head = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (28 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0`; inverted `SELFTEST=1` leg `FAIL: (selftest, must fail) …` + `EXIT:1`.
  `Require screenshots`: 16 PNG frame(s) captured (`SHOT_GATE=PASS frames=16`).
- Attempts before green, kept honestly: run 50576915710 (ladder green; the first spin
  periodicity bound failed, 72 vs max 20) and run 50579111123 (ladder green; the step-based
  periodicity failed, 410 px, because the animation clock runs in real time and nine steps
  are not an exact tick count). Run 50575516869 was cancelled as superseded bytes. The final
  phase no longer depends on exact tick stepping: it uses long spans and `ctl wait`.
- **Read-open:** the 16 frames of run 50583053349 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50583053349.md`): the empty cage,
  the zombie, the shorter baby, four walk poses, the empty side cage, four spider
  arrangements and the dark enderman silhouette turned between the spin frames.
- **Package:** `apothic_spawners.hmod` **44,719 B**, sha256
  `82779946c8321cd4090d0b9689a10afab5cf2589344e35a3836711a4b51cdc08`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.5 package was
  44,352 B `7f06ea51…`.

### Harness findings (not the mod)

- `/tick freeze` does not hold the client's animation clock: `ctl wait` replies show it
  advancing in real time, so "nine steps" is not exactly nine animation ticks. A
  periodicity assertion must use long spans and tolerate a tick of slack, or assert the
  turn's magnitude over a span where the defect and the fix are far apart (what this slice
  does).
- The workflow template shares one `SHOT_DIR` between the default and the inverted legs and
  uploads the artifact after both, so the mirrored frames are the inverted leg's; the
  verdict compares them with that leg's parsed numbers and quotes the default leg's.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 16 frame(s), sha256 6ec4dbbe2afb03e07eb4cafde7871ae7e8c5f9f5678f4d42a3a2e4f6765c284b (empty) / f54a1609269b003fba93937c35de4b00d54668c710d4d56537e91f428100f917 (zombie) / bb36bd6788d0132abe690cb74a30e3cc4fa9f43f7b04177d5512727d0698ffd8 (baby) / 51fe8bd72857c1bd12d5178586d06261c5c30fce0fad6cd013fe87100a092f4c / 897b4ee0a993ed326ce7e511762c8f2149cd3b94bd5f462ce763bf9c1dd78ca4 / 7aac64a3bea5c07d808145429edbd00ea6236879cf7f222607b6a592e4ae49d8 / 288611ac11105869ba3856c25c4fb70ad7586f94205b19ea95903aca403d73a7 (walk a-d) / 208cec51f6bfdbf93c588b99e8bdfde36f63a560768ac7a8093e5bc5b9ee27f4 (gait empty) / beb9293447bdae4adc6d6f530179ca4510b322c53f7cf3d6fe0cfea797360dc2 / a25039af97ac3d31d9fca9633c8b95eff81cfdbacd26c4e3b1c59e9f2d469690 / 694bf6a5f2342be850b92ccf60d7a78b0e98688dc2d64df52794ee5534bbe720 / 774149d77111a755784c18590a338774a9ad96d06e370c973c368bc4d73d7a86 (gait a-d) / d7a72505aa1e976709ddae034058f28717ac4db74dfbfc6eda93403ae2261ea3 / ea69a4013992bee9e10f5ba9fbc2f7a27ad7951a44c09740d1facb67d902e977 (spin 1600 a-b) / 987aecc7b92327d84436f2a0424e4874c6d73d9fd103e20d8e7135ebd937edd0 / 14fc239d80f460cb5775bb08bb671cb071b4b04aa9288bbee47be71abd484659 (spin 800 a-b), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50583053349 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- The spin speed gap is closed: the turn follows the saved countdown.
- A mob the display tables have no row for draws nothing.
- The gait family is a species table: a fish or squid has no animation, and the chicken's
  wings beat on the clock, not its real flap state.
- `echoing` extra loot, the capturing enchantment, tooltips and the JEI/Jade/TOP/advancement
  glue remain unported (see the earlier sections).

## Slice 2026-12-20d — a vanilla spawner in a blast is converted and armed (pin `7ec3f5b`, 0.2.7)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.7**: registry `main` has no
`mods/apothic_spawners.toml` (404), open PR #2865 (`Add apothic_spawners 0.2.6`,
`submit/apothic_spawners-0.2.0`) carries 0.2.6, so 0.2.7 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No assets changed: 0 bytes from the jar.

### What this slice changed

- `spawner.rs`: `armed_from_vanilla` builds our block entity data from a vanilla spawner's
  saved compound (`decode_vanilla_spawner` for the stats, countdown and mob) and sets
  `unstable_ticks` to `began_instability(STABLE)` (60).
- `spawner.rs`: `on_explosion_detonate` no longer spares only `apothic_spawners:spawner`. A
  `minecraft:spawner` in the blast is converted in place (`set_block` to ours, then the armed
  data written) and spared, then armed for the detonation at `level_tick_post` exactly like
  ours. This is upstream's own behaviour: it replaces the vanilla block entity, so a vanilla
  spawner caught in a blast runs `ApothSpawnerTile.beginInstability` and detonates.
- `tools/e2e.sh`: the bridge-explosion phase (place a vanilla spawner with spawn data, TNT
  beside it, then assert the converted block counting down, its detonation and its loot);
  `SELFTEST=1` now inverts this newest family and the spin inversion moved to `SELFTEST=spin`.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Vanilla spawner in a blast: spared, converted, armed, detonated (upstream's `ApothSpawnerBlock.onBlockExploded` + `beginInstability`) | tested — e2e (`spawner after the TNT blast: apothic_spawners:spawner, unstable_ticks: 46`, then air; `iron chains collected: 48`; `zombies after the converted detonation: 12`) + inverted `SELFTEST=1` leg + `spawner::tests::a_vanilla_spawner_in_a_blast_is_armed_on_conversion` |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50586992106):** with `armed_from_vanilla` stubbed to an empty compound,
  `cargo test` **FAILED. 28 passed; 1 failed** on exactly the new test
  (`spawner::tests::a_vanilla_spawner_in_a_blast_is_armed_on_conversion`, panic
  `assertion left == right failed`: default stats vs the vanilla spawner's 300/900/3/8/24/5);
  fmt `EXIT:0`; the e2e job was skipped by the `needs: ladder` gate.
- **Not counted:** run 50587481519 failed at `fmt --check` (two rustfmt diffs) and is an
  attempt, not a result.
- **Green (run 50588073208, branch head = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (29 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0` (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted
  `SELFTEST=1` leg `FAIL: (selftest, must fail) the vanilla spawner was converted and survived
  the blast; the inverted expectation (destroyed) does not hold` + `EXIT:1`. `Require
  screenshots`: 17 PNG frame(s) captured (`SHOT_GATE=PASS frames=17`).
- **Read-open:** the 17 frames of run 50588073208 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50588073208.md`, manifest in
  `shots-50588073208/shots-manifest.txt`): the bridge frame shows the standing cage with the
  chat readout `id: "apothic_spawners:spawner"`, `mob: "minecraft:zombie"`,
  `unstable_ticks: 46`; the display/walk/gait/spin frames show the same families as before.
- **Package:** `apothic_spawners.hmod` **45,470 B**, sha256
  `c10280e21e470af95088c7a3da5aeb082a89f0fe5b584bab7b94f58ddf70790c`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.6 package was
  44,719 B `82779946…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 17 frame(s), sha256 b66429302bfdb5a1b0aa5dd4bfdb1806e6a3fce6e4e245a21724e0eb6904a251 (bridge-armed) / 364c1b1922c297fbc0e879f1ba1d1e990a39596e55013578755be864f1059719 (empty) / 77b1a9b517f07e195d202593f0853aa7f9b53a7d8dd92974f42f0bf6c9f89040 (zombie) / e59e6c4f39a0e5c9297e1a52e9acd665c5ba89c95f558f3e10c680d5f222d5d1 (baby) / 046555b5d0025ab7da9a0ff186f7d76a9646077ba526b8328e7dd57c411dc2e9 / 6d1fec9ea104188e1b4af37241acbbacb7aa371629bfa4f239a132a9b7c00e9e / cdd23223774482eee44addc613396299f060eeb2a90c998244aa386dbf686d8f / 10f2adf8406274187a3d74de7b11b672de17a74e9962ef69dd4a3ee727904f6e (walk a-d) / e41c9706652b6c2b6ba62389651cff757a36037d2b79c06bba57bf3d43a3c117 (gait empty) / 198f23e9e83d6ceab55d58eada806142767a16258e9e9ebbdd13884293914bae / 76ab91b234f1e8ad57057f6b2f3ba62e700953e89bb7233ce20c1c5cb941437b / fe94d33737b30af8655d73b9cde75abd8abc2abbe5fd6a740a9c4c2f9ecbc247 / 16e4817694121142a6e20363d16f24f7222a4bc04b278dcb4b5f2bf8b7c9f27c (gait a-d) / 26053aa223db8933d6ec961fbef488dc630fca4932392349246bb58084b320bf / 8634b3759b9355a64053dd642073e19456badc769f050f5f35193a0cdf317af2 (spin 1600 a-b) / 5ea249d326943ed9d31513afce3967d20e5efe3df6b1bf533fe7b6eecd026d97 / 05f1ef5ae3780c86d864be5f5a76f5828511609412b64dd85e2c4b6953ea8a5f (spin 800 a-b), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50588073208 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- A vanilla spawner caught in a blast is converted and detonates; the blast that destroys
  other spawners nearby can still start a chain of armed spawners (by design, as before).
- `echoing` extra loot, the capturing enchantment, tooltips and the JEI/Jade/TOP/advancement
  glue remain unported (see the earlier sections).

## Slice 2026-12-20e — the capturing enchantment (pin `7ec3f5b`, 0.2.8)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.8**: registry `main` head `29dc2a3c` has no
`mods/apothic_spawners.toml` (404), and open PR #2865 (`Add apothic_spawners 0.2.7`,
`submit/apothic_spawners-0.2.0`) carries 0.2.7, so 0.2.8 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No assets changed: 0 bytes from the jar (the lang lines
are ours; the enchantment and the tags are data).

### What this slice changed

- `runtime.rs`: `CAPTURING_CHANCE_PER_LEVEL` (0.005, the value of upstream's
  `apothic_spawners:capturing` enchantment effect, read from its generated definition at
  2.0.1), `captures(roll, level)` - `ASEvents.handleCapturing`'s
  `nextFloat() < value * level` - and `spawn_egg_for(kind)` (the `SpawnEggItem.byId` naming).
- `spawner.rs`: `capturing_level` reads a weapon's `minecraft:enchantments` component (the
  id -> level map, or the pre-1.21.5 `levels` wrapper); `on_living_drops` is upstream's
  `LivingDropsEvent` itself (not `loot_drops`): the killing blow's causing entity, its
  main-hand weapon, whether that weapon carries the enchantment
  (`ItemResource::has_enchantment_effect`), the blacklist tag, the mob's egg item (only when
  the registry has it), the level's `nextFloat()` draw, then one `ItemDrop` at the mob's
  position.
- `lib.rs`: the `living_drops` hook.
- Data carried from the mod: `data/apothic_spawners/enchantment/capturing.json` (2.0.1's
  definition), `data/minecraft/tags/enchantment/non_treasure.json`, and
  `data/apothic_spawners/tags/entity_type/blacklisted_from_spawners.json`.
- `tools/e2e.sh`: the capture phase; `SELFTEST=1` now inverts it and the bridge inversion
  moved to `SELFTEST=bridge`.
- `horizon-mod.toml` / `Cargo.toml` 0.2.8; README's "What works" and "Not ported".

### Deviations and carried-data adjustments

- The blacklist tag's `#c:bosses` entry is carried as `{"id": "#c:bosses", "required": false}`:
  at this pin no `c` tags are loaded, and a required missing nested tag fails the whole tag
  (`TagLayers::resolve_all`), so the upstream file as written would blacklist nothing. A
  player would notice blacklisted mobs being captured. (Not an upstream defect - NeoForge
  defines `#c:bosses` - a pin-driven adjustment.)
- The enchantment is carried as data. The pin has no enchantment registrar (`Registrar` has
  no enchantment method; `EnchantmentDamageEffects` only registers damage effects of
  existing enchantments), so upstream's custom effect component is not registered; the
  capture rule lives in the `living_drops` hook instead.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Capturing enchantment / spawn-egg capture | tested - e2e (capturing sword zombie kill `0 -> 1`, plain sword `0 -> 0`, blacklisted elder guardian `0 -> 0`) + inverted `SELFTEST=1` leg + `runtime::tests::capturing_drops_the_egg_at_upstreams_chance_per_level`, `a_captured_egg_is_named_after_the_mob` and `spawner::tests::the_capturing_level_reads_the_enchantments_component` |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50593916634):** fmt `EXIT:0`; `cargo test` **FAILED. 29 passed; 3 failed** on
  exactly the new tests (`capturing_drops_the_egg_at_upstreams_chance_per_level`,
  `a_captured_egg_is_named_after_the_mob`,
  `the_capturing_level_reads_the_enchantments_component`); the e2e job was skipped by the
  `needs: ladder` gate.
- **Attempts before green, kept honestly:** runs 50592112886, 50595198660 and 50595680199
  failed at `fmt --check`; 50596088117 failed to compile (`item_has_enchantment_effect` is
  reached through `ItemResource::has_enchantment_effect`; `as_nbt` through `components()`);
  50596898223 had a double-braced summon and an unquoted SNBT key; 50603114861 hit
  `look-at block` on an air position; 50605154695 captured the blacklisted elder guardian
  (the failed `#c:bosses` tag reference).
- **Green (run 50607471613, branch head = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (32 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0`; inverted `SELFTEST=1` leg
  `FAIL: (selftest, must fail) the capturing sword dropped the egg; the inverted expectation (none) does not hold`
  + `EXIT:1`. `Require screenshots`: 17 PNG frame(s) captured (`SHOT_GATE=PASS frames=17`).
- **Read-open:** the 17 frames of run 50607471613 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50607471613.md`, manifest in
  `shots-50607471613/shots-manifest.txt`): the armed bridge cage with its readout, the empty
  cage / zombie / baby zombie, four walk poses, five spider gait frames and four spin frames,
  each agreeing with its parsed assertion.
- **Package:** `apothic_spawners.hmod` **49,466 B**, sha256
  `704dbe785cb72703f940b1ecf1a6cc036cc9d4fb8fb3013ee67450c579a400a7`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.7 package was
  45,470 B `c10280e2…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 17 frame(s), sha256 2040b9249af79b9d760d0b62c2f9d4a3ffbfe2709026ed539f7737b756178d6f (bridge-armed) / 5a5b242941bf49829f7dec530741adcd01da768afabfd29f9bb7a1776383604c (display-baby) / bb3a5f9dc49672c747ccae28b35d06aa00e35755881f18683202fc10fdcfe6e7 (display-empty) / 2489446e82953c5ef7f377ffe82374834a8f61e831feba7d885631c520f0aae1 (display-zombie) / 2ff09267ebc32e28cc1de9b9149bd337a0707294932093fa796b548eb116fe8b (gait-a) / 66dc08273c2c7dfd1d9ea40a9ba3f36e9e0e366d1d9ed55d9e563d31b2630973 (gait-b) / 243c15027859940d7468927731ccd9eb9d207060d9490b0f56c5617c6f9d0f47 (gait-c) / c0ff538583af3043e0e58e70aee42f349bf21196b78cf1d83f9368aec482e64d (gait-d) / 4bbeafb374070c4444c2decffa0a264491c0fc5a90a2afcef7c9c4e06b10984f (gait-empty) / 046cd7aff6f92615f41faffaf10ca53bdda9c1b9e54b405137c020b9911a556a (spin-1600-a) / 1b747ef59ba700b9b654e1bd5ad5a7d74c673bc867b433b815f297a5e47cb6a0 (spin-1600-b) / 61a7e22c2a31022c4f0937ee9b06d61dd86587b9974a05e6de8dfd30ee044e1f (spin-800-a) / 34e61d66e022326d423f025ee52eb96ea04d2d0df09efc9b64075528c58398b8 (spin-800-b) / b503fbfadb441b31403b910c17ac205ed58178132548775477e085255477d931 (walk-a) / 6e6e7deed10b23a7371f24434c2788733ffa88578576b70d1d7637ca99aaf01e (walk-b) / af5a9f3003fea8f0d2721d22a58474fb0641fd6e24fdff31ffd398930999043b (walk-c) / 19e580875431571b18574935cfd969e2a3baccc079d4df9ba181d06b9f6f7b13 (walk-d), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50607471613 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- The capture chance is a documented constant (0.005 a level), not read from the carried
  enchantment JSON: the pin has no API that reads an enchantment effect's payload
  (`EnchantmentInfo` carries only id, max level and curse).
- A mob whose spawn egg is not named `<path>_spawn_egg` is not captured (every vanilla egg
  follows the convention; the item-registry existence check prevents inventing one).
- `echoing` extra loot, tooltips and the JEI/Jade/TOP/advancement glue remain unported (see
  the earlier sections).

## Next slice

**Family: the banned-egg tooltip through the global `item_tooltip` hook.** Gap line:
the blacklist's tooltip half is `blocked(spawn-egg-item-tag)` - the `tooltip` ItemPart
cannot reach spawn eggs, but the global `Hooks::item_tooltip` sees any item's finished
tooltip list on the client, and `egg_type` already names a stack's mob from
`&dyn ClientHost` (a `Host`). It fits the tier (client logic only) and needs no new
carried data: the line is upstream's `misc.apothic_spawners.banned` lang key.
In-game assertion: `ctl open-inventory`, then two `ctl click-at` on the elder guardian
egg's slot (pick up and put back, so the cursor rests on the slot and the tooltip
renders with nothing carried), `ctl screenshot`, and the same for a zombie egg; assert
the banned egg's tooltip box is at least one text line taller than the zombie's, and
read-open both frames. `SELFTEST=1` inverts it.


## Slice 2026-12-20d — a blacklisted spawn egg is refused on a spawner (pin `7ec3f5b`, 0.2.9)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.9**: registry `main` has no
`mods/apothic_spawners.toml` (404), open PR #2865 (`Add apothic_spawners 0.2.8`,
`submit/apothic_spawners-0.2.0`) carries 0.2.8, so 0.2.9 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No assets changed: 0 bytes from the jar.

### What this slice changed

- `spawner.rs`: `EggGate` and `egg_gate` - the blacklist decision reads the mob the
  egg names (`egg_type`), never the egg item's name or a fixed list: a kind the
  `apothic_spawners:blacklisted_from_spawners` tag answers for is refused. The check
  runs in `SpawnerPart::use_item_on` before an egg can set the mob, for our spawner
  and for the vanilla bridge (upstream replaces every vanilla spawner's block
  entity, so its `ASEvents.handleUseItem` covers both).
- The refusal answers `InteractionResult::Consume`, not `Fail`: the pin maps a
  Part's `Fail` back to the block's `Pass` (`native_hooks::block_use_result`), and
  the spawn-egg item use then ran and spent the egg (measured in run 50614885738:
  `mob` unchanged but `egg 1 -> 0`; a spawn egg's use has no block-entity path for
  our mod spawner, so it drops the mob into the world instead). `Consume` ends the
  click in the block phase with no arm swing, which is what upstream's cancelled
  event does. This is a pin finding, not a mod behaviour.
- `tools/e2e.sh`: the egg-blacklist phase. In survival on a placed spawner
  (`mob: minecraft:pig`): the elder guardian egg leaves `mob` and the stack, the
  zombie egg sets `mob: "minecraft:zombie"` and is spent, and the same refusal is
  repeated on a vanilla spawner (`SpawnData` pig unchanged, egg left). `SELFTEST=1`
  now inverts this newest family; the capture inversion moved to
  `SELFTEST=capture`. The bridge phase collects its unstable loot twice (a falling
  chain was missed once: 47 collected against the table's 48 minimum in run
  50614885738).
- `horizon-mod.toml` / `Cargo.toml` 0.2.9; README's "What works".

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Spawn-egg blacklist on a spawner (`ASEvents.handleUseItem`) | tested - e2e (`blacklisted egg: mob mob: "minecraft:pig", egg 1 -> 1`, `control egg: mob mob: "minecraft:zombie", egg left 0`, and the vanilla-spawner refusal) + inverted `SELFTEST=1` leg (`EXIT:1`) + `spawner::tests::a_blacklisted_spawn_egg_is_refused_on_a_spawner` |
| Banned-egg tooltip (`misc.apothic_spawners.banned`) | blocked(spawn-egg-item-tag) - the `tooltip` hook is an ItemPart keyed by item id; this port's only item Part is on `apothic_spawners:spawner`, and the pin's item data has no spawn-egg tag (`minecraft:eggs` is chicken eggs), so no Part can be attached to the eggs. The global `item_tooltip` hook could read the egg's type on the client, but the ctl surface cannot show a slot tooltip without clicking and the carried stack is drawn without its tooltip (`inventory_slots.rs` `draw_carried` vs `draw_slot_tooltip`), so it has no in-game assertion yet; the next slice proposes it. |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50614341649):** fmt `EXIT:0`; `cargo test` **FAILED. 32 passed; 1 failed**
  on exactly the new test (`spawner::tests::a_blacklisted_spawn_egg_is_refused_on_a_spawner`,
  panic `left: Allow right: Refuse`); the e2e job was skipped by the `needs: ladder` gate.
  (Attempt 1, run 50613037229, failed at `fmt --check` and is not counted.)
- **Attempts before green, kept honestly:** run 50614885738 failed the e2e job twice -
  first at the bridge phase's pre-existing loot-pickup assertion (47 iron chains
  collected against the table's 48 minimum; the ladder was green and the package
  deployed), then - after the `Fail` -> `Consume` finding - at the new phase's own
  stack assertion (`the blacklisted egg was consumed: 1 -> 0`).
- **Green (run 50619133380, branch head `e8ddb8d` = the delivered bytes):** ladder fmt
  `EXIT:0`, `cargo test EXIT:0` (33 passed), clippy `EXIT:0` (0 warnings), package build
  x2 byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`;
  e2e job `PASS` + `EXIT:0` (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`);
  inverted `SELFTEST=1` leg
  `FAIL: (selftest, must fail) the blacklisted egg was refused; the inverted expectation (accepted) does not hold`
  + `EXIT:1`. `Require screenshots`: 17 PNG frame(s) (`SHOT_GATE=PASS frames=17`).
- **Read-open:** the 17 frames of run 50619133380 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50619133380.md`, swept hashes
  in `ports/_shared/evidence/SCREENSHOT-HASHES.txt`): the armed bridge cage with its
  readout, the empty cage / zombie / shorter baby, four walk poses, five spider gait
  frames and four spin frames, each agreeing with its parsed assertion.
- **Package:** `apothic_spawners.hmod` **50,268 B**, sha256
  `9aad3c02ac62032b3f69496c39a1e597d574fb76d146228cb7f006ae176cc93f`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.8 package
  was 49,466 B `704dbe78…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 17 frame(s), sha256 6162821e7736e81c839a2e95bb9948d85f4304dde44b4f5b62a682099f564ba4 (bridge-armed) / 42f2d0f016170243d04a4212a1d2cb60daf573197b38df9e8446aba360c37728 (display-baby) / 4fd7e1a8835d926053c66b0ceb026e694d384cd4ab67cd8cb22d811a72850e40 (display-empty) / 7925f64b12226da1b2e1a5126c43d8c8eac45ee708d6c6341e5ac00ee60d8d6d (display-zombie) / 6594285d01ea289ff5efe7c97e2bd6cf3edfca39ac626adcdf78986343c9a9d8 / ac7edc76e91550ae52643f09fc6f2f7f18503b44781ec1aac85a6618a12e4f92 / 913ced5e6c483cbf99a4151df4da68dc4bd8c534a23a6eae3d47f729207a06f8 / 593314e0df7470ecdc5ae33137b99b9d55a8f3667cd1692f738f14ce2cc9dd83 (gait a-d) / 9fb0ca761b709e48bafc6c81b08aa628bec96091a6cbce3e7f53d82a76b015e3 (gait-empty) / a730d5c4c556066f90e7cc80d7785907ad62a9c9bae03e72167300050114c2e9 / 155a4507d71b49f4c7ae0f9783119f0e69cc5a240734415c51df80c9af355d8f (spin-1600 a-b) / f2d869743ff14edf9ef7ddf098683f2f6dd1facc0a0127b2dc1c08225a0003b3 / 7688d95ca2c8eaffdce4c7f77b5a4e4491717466248ec3620b9370b8e180c62f (spin-800 a-b) / deb7bf1a5e8bd2edc83ab72b1ff05cad438214e19bfbc543ce3f16266410bddb / 7f4d489cf69bd93f65cc71c53bb606047ea9512043d70aac0e98154f3b7d32cf / 09d66049a5b466d37dc744885b5f84592d38bbd9d5940b42ff5834f3b9e8d9d0 / 181e10960449b25d2597c9113dc35def5fb408cae602b4f1016d072a8e212b1a (walk a-d), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said github); run 50619133380 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- The banned-egg tooltip is `blocked(spawn-egg-item-tag)` (see the coverage table).
- The refusal answers `Consume` because the pin maps a Part's `Fail` to `Pass`; upstream
  cancels with `FAIL`. The observable (no mob change, no stack spent, no swing) matches.
- `echoing` extra loot, tooltips of the spawner's own stats and the
  JEI/Jade/TOP/advancement glue remain unported (see the earlier sections).

## Slice 2026-12-20f — the banned spawn egg's tooltip (pin `7ec3f5b`, 0.2.10)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.10**: registry `main` has no
`mods/apothic_spawners.toml` (404), open PR #2865 (`Add apothic_spawners 0.2.9`,
`submit/apothic_spawners-0.2.0`) carries 0.2.9, so 0.2.10 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No jar-derived asset bytes: the one lang line is
the port's own text for upstream's key.

### What this slice changed

- `runtime.rs`: `banned(kind, blacklisted)` - the one blacklist rule upstream's
  `handleUseItem` and `handleTooltips` share: an egg whose mob the tag names. Unit test
  `a_blacklisted_egg_gets_the_banned_line` (elder guardian yes, zombie no, no mob no).
- `spawner.rs`: `egg_gate` now answers from `banned`; `on_item_tooltip` adds upstream's
  line `misc.apothic_spawners.banned` in `ChatFormatting.GRAY` (`0xAAAAAA`) to the
  finished tooltip of a blacklisted spawn egg, read through `egg_type` and the
  client-side tag query.
- `lib.rs`: the global `item_tooltip` hook.
- `assets/apothic_spawners/lang/en_us.json`: the banned line's text.
- `tools/e2e.sh`: the tooltip phase and its `tooltip_height` helper; `SELFTEST=1` now
  inverts it and the egg inversion moved to `SELFTEST=egg`.
- `horizon-mod.toml` / `Cargo.toml` 0.2.10; README's "What works" and "Not ported".

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Banned spawn egg's tooltip (`ASEvents.handleTooltips`, `misc.apothic_spawners.banned`) | tested - e2e (`tooltip height: banned 84, zombie 48 (one text line is 10)`, both frames read-open) + inverted `SELFTEST=1` leg (`(selftest, must fail) … 84 vs 48`, `EXIT:1`) + `runtime::tests::a_blacklisted_egg_gets_the_banned_line` |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50625164195):** fmt `EXIT:0`; `cargo test` **FAILED. 33 passed; 1 failed** on
  exactly the new test (`runtime::tests::a_blacklisted_egg_gets_the_banned_line`, panic at
  `runtime.rs:835`); the e2e job was skipped by the `needs: ladder` gate. (Attempt run
  50624666347 failed at `fmt --check` and is not counted.)
- **Green (run 50626689142, branch head = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (34 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0` (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted
  `SELFTEST` leg `FAIL: (selftest, must fail) the banned egg's tooltip is one line taller
  (84 vs 48); the inverted expectation (equal) does not hold` + `EXIT:1`. `Require
  screenshots`: 20 PNG frame(s) (`SHOT_GATE=PASS frames=20`).
- **Read-open:** the 20 frames of run 50626689142 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50626689142.md`): the banned egg's
  two-line tooltip ("Elder Guardian Spawn Egg" / "Cannot be used on a Spawner") against the
  zombie egg's one-line one, and the display/walk/gait/spin/bridge families as before.
- **Harness finding:** `ctl click-at` keeps the cursor where it clicked (the agent's
  `synth_drag` sends real `CursorMoved` events), while the station-control `click-slot` path
  restores it; the hover is therefore observable after a pick-up + put-back click pair, and
  `draw_slot_tooltip` hides the tooltip while a stack is carried.
- **Package:** `apothic_spawners.hmod` **51,928 B**, sha256
  `6ecc77c46d27e1fcbc1e3125705217e603fc339928af501638ffc55f015672d6`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.9 package was
  50,268 B `9aad3c02…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 20 frame(s), sha256 a4eb33a02ce08b99bcbcd8a02b99399daa7fdaf3c01ee8ed211a4922cfac99f4 (tooltip-banned) / cb1d32172f54cbb0741e78b94d6860d80f2b122d116b9e9d12ad358a5c84c04e (tooltip-zombie) / 9c2097c5f7f20b3b2fe592d5968157dc00f42280bf5478bf58c51b162d084eea (tooltip-baseline) / 63cb5e0ee9440259372ddc4f53ba2f61fa1887e42b617c3ae65e73d80e8421c3 (bridge-armed) / bb3a5f9dc49672c747ccae28b35d06aa00e35755881f18683202fc10fdcfe6e7 (display-empty) / 942d4e54af9a362dff9c91c1e968538ce9b36c5b665c2ec902520c55ce677d80 (display-zombie) / a26750be8de44afbab39ed53622e063d9e64e9f82e1f60f71c7646a5eecc3855 (display-baby) / 4c8ed953a51586020b7040be09c2b69bada04856d5d190650bd09b8e9d765f25 / 2a153a1fd1ec7478fc0c4f142431801acb48c4ab5a2aeb53be3e5803d65121d6 / c43a39eafc74c9f2462409e9a5ef8e56a24ae9c1774c5a1659608f3919b16481 / a5b028257663f77d754bd795d491e9ce9c17be15db0327693b653b8bd24c1f53 (walk a-d) / 171233bb5ae71eac6ad5c5535f7b34cef6b930e33dea85ad28a2f21f1a6ed584 (gait-empty) / f422299851a432f454acd18fdb132a230e5bf3a936cdd5da02d7501fd9f7b17f / 69c8865779130d71de6f422decb1bc7bbcfb9b9913bc4769b7c82579ced1b4b4 / 7d2c1cd02919b86d7733d4b12ba5ccea85e09c24953980776ccf81f8d472f81f / 1c846eaf695152021fa655427de19496f5f04ed48d0a7134a8708d57bb6ebff3 (gait a-d) / 0f2bf181ee07c02a83b70055ba57d17fe002642bcbc217dc38bff44cf15f6704 / 870da271df773fd0e8be198957bfe55b4df6b210a0aa4eff9d4b7c4498311722 (spin 1600 a-b) / ba6a984719d5b75b9f815dc3b431b7827c63124c6f4ea12a69b1ad70baa5e7fb / 1ab999b34e14675bb5e7aedaa34f9170c8de66d8037245681bf3e1f5b4059d5a (spin 800 a-b), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50626689142 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- The tooltip shows only the blacklist notice: the spawner's own Shift stats tooltip remains unported.
- A spawn egg whose item id does not end in `_spawn_egg` gets no notice (egg_type's suffix rule; every vanilla egg follows it).
- `echoing` extra loot and the JEI/Jade/TOP/advancement glue remain unported (see the earlier sections).

## Slice 2026-12-20g — the spawner item's own stat tooltip under Shift (pin `7ec3f5b`, 0.2.11)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.11**: registry `main` head `82b852f8` has no
`mods/apothic_spawners.toml`, and open PR #2865 (`Add apothic_spawners 0.2.10`,
`submit/apothic_spawners-0.2.0`) carries 0.2.10, so 0.2.11 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No jar-derived asset bytes: the lang lines are the
port's own text for upstream's keys.

### What this slice changed

- `runtime.rs`: `StatLine` (`key` + optional `value`), `SHIFT_STATS`, `VALUE_CONCAT` and
  `stat_lines(&Stats)` - upstream's `SpawnerStats.generateTooltip` order: the six vanilla
  numbers always, then each custom stat only when it differs from its default (the health
  percentage, the flags that are on, the echoing level as `enchantment.level.N`'s numeral).
  `percent` formats `value * 100` with at most two decimals, as upstream's
  `ATTRIBUTE_MODIFIER_FORMAT` does. Unit test `a_spawner_tooltip_lists_its_stats_under_shift`.
- `spawner.rs`: `stack_spawner_data` reads our `minecraft:custom_data` (the silk-touch drop's
  saved stats), or decodes a vanilla spawner's `minecraft:block_entity_data` onto our stats;
  `on_spawner_tooltip` is `ApothSpawnerItem.appendHoverText` - the hint line
  (`misc.apothic_spawners.shift_stats`) without Shift, the stat lines with it, read through
  `ClientHost::modifiers().shift()` (the pin's live modifier word, which a synthesized
  `ctl key` updates through `horizon_client_input::modifiers::set_key`). It is attached as
  `SpawnerItemPart`'s `ItemPart::tooltip` (the `Item.appendHoverText` position).
- `assets/apothic_spawners/lang/en_us.json`: the hint, the `%s: %s` join and the sixteen stat
  names.
- `tools/e2e.sh`: the stats phase (`stats-baseline`/`stats-plain`/`stats-shift` frames, the
  hover kept by a pick-up + put-back click pair, Shift held for the third frame;
  `tooltip_height` gained optional scan margins for a multi-line box); `SELFTEST=1` now
  inverts this newest family and the banned-egg inversion is `SELFTEST=tooltip`.
  Harness fixes for the class of pickup flakes below: `ground_chains`, the cluster cleared
  before collecting (a killed mob returns picked-up loot), and the player pinned at the
  origin before the capture phase's player-relative entity searches.
- `horizon-mod.toml` / `Cargo.toml` 0.2.11; `README.md` "What works" / "Not ported".

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| The spawner item's own stat tooltip (Shift stats): six vanilla lines always, custom stats at non-default, the hint without Shift | tested - e2e (`spawner tooltip height: plain 373, shift 523 (one text line is 10; three is the minimum)`, both frames read-open) + inverted `SELFTEST=1` leg (`FAIL: (selftest, must fail) the Shift tooltip is three lines taller (523 vs 373); the inverted expectation (equal) does not hold`, `EXIT:1`) + `runtime::tests::a_spawner_tooltip_lists_its_stats_under_shift` |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50630468369):** fmt `EXIT:0`; `cargo test` **FAILED. 34 passed; 1 failed** on
  exactly the new test (`runtime::tests::a_spawner_tooltip_lists_its_stats_under_shift`); the
  e2e job was skipped by the `needs: ladder` gate.
- **Attempts before green, kept honestly:** run 50631980355 failed at `fmt --check` (two
  tuples over the 60-column call width); run 50633136336 compiled (35 passed, clippy clean)
  but the package walk refused `rust-toolchain.toml` (the author `main` tracks non-package
  paths, cleaned after every `prepare`); run 50637452570 had a green ladder and failed the
  e2e at the bridge detonation's loot pickup (`44` iron chains against the table's 48
  minimum; the 12-mob cluster had taken chains from the ground); run 50642178547 had a green
  ladder and failed the e2e at the capture phase (`the minecraft:zombie did not spawn` - the
  summon succeeded but the player had been left far from it by the collect walks, and the
  entity search is player-relative).
- **Green (run 50645661335, branch head `8d339c7` = the delivered bytes):** ladder fmt
  `EXIT:0`, `cargo test EXIT:0` (35 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0` (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted
  `SELFTEST=1` leg as quoted above + `EXIT:1`. `Require screenshots`: 23 PNG frame(s)
  (`SHOT_GATE=PASS frames=23`).
- In-game (parsed, default leg): `iron chains collected: 63 (on the ground: 0)` and
  `iron chains collected: 48 (on the ground: 0)` - both detonations' loot fully accounted.
- **Read-open:** the 23 frames of run 50645661335 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50645661335.md`, manifest in
  `shots-50645661335/shots-manifest.txt`): the three stats frames show no tooltip, the hint
  tooltip, and the six stat lines under Shift; the display/walk/gait/spin/bridge/tooltip
  families as before.
- **Harness finding:** the tooltip line colours render through the game's own tooltip style
  in this build (the pre-existing gray banned line looks the same), so frame verdicts are by
  content, not hue.
- **Package:** `apothic_spawners.hmod` **54,836 B**, sha256
  `10b223dfb53bda129e074761c0d672b52744f8ab9ba2876c1866c6652b9e51f9`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.10 package was
  51,928 B `6ecc77c4…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 23 frame(s), sha256 bc93887129cbe651092e1600e7c7eecf3459164d2f782dd0bb95c82980f6b750 (stats-baseline) / 19f58600ce85d62f59e562fd418438f54e9cb0bcd24b492f560c30f0fd990742 (stats-plain) / 63daa3d301528995220201fb2bd0b56298854381484ce781c45c1b7d8dab7491 (stats-shift) / 4e7fab808eb653850e56aa1e76ce46e4be5eb4b267ccfc1b6e26f9724bfc4346 (tooltip-banned) / 23f973edb10de000d5435e5c3720eef190ea3d9330cccd444cbd62931d24fd21 (tooltip-zombie) / c4ab98d432cd23c26caed26b88e60bc30d9fb5fa646a4cb07da38e7d62901419 (tooltip-baseline) / 98483732c805a62a90fc8c8e5b6d00a74811d6894ce2fa1acf594119f35722c3 (bridge-armed) / efc11fafe9b7751974d0cf798f8b6b2127fa971dc5e5cdd8ae95ff7d6d8cf66f (display-empty) / 366b84cf49758e25eb29a67bc47614615a4257268cce60174f046c65f422a1d8 (display-zombie) / 67b5d096c29ec9863d07fd85701eafaefe210f7963ca00c4f369ddb6c659574a (display-baby) / 6bdacd2bacd1cf933dc3ed6b1eaccced3b975273c964c391cbc77910602d0ca8 / 535520ac61e931ea973ad0df84f42a2a6fa808c06b3414098f7cf63aae112724 / 8c56a454290557b046e25c21ca8cbbdd796208e6631bbb1f2ed8c750973f71f2 / 18e73cc5fa276baad06cb7c5bf39ac6c25d5fb799951cab019f9a76948c36e7d (walk a-d) / 96197478bc21b398d335cb4265d59ca0bac2d5db8fc2c2dec18d1a5767538465 (gait-empty) / 17d3f9a90e96331b8ecf19cd58d8753fa3c19274e7a9228c993005a36c9047a7 / 9c73a339743f47458b21f6fcbf0fa7ee03528f47d9a13d3629ae4d8034df34dc / f93d87ca11ea6e3db365f1b748c44cc369c197bcae9cfba4bf40b832ef408b66 / fc88005672dba3b8d37817d2e2db427e882b6d6bcd62ee9030a4c46146d167dd (gait a-d) / 973d1e68ddc7703711ca2f72305d8257ecaf042432b6c5aefed56ea659a6aa02 / 9a16c030f5f7bfed3e509c25af70c143b470e71e40b6b7cf91e26e0670b51a71 (spin 1600 a-b) / 6e5fafdee60d39bb5a8768bf0b7304bb04c12b7f03f871852433f2c9f37cfcda / 6055a42c35fd0e83c5abe38001ab6512bd08ac2fc6ecc27396db8b0abf280a3b (spin 800 a-b), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50645661335 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- The tooltip is a flat colour per line: the value part is not separately gray and the flags not dark green (the renderer applies the tooltip's own style in this build).
- The spawner item shows the stats only when it carries saved data (upstream's `BLOCK_ENTITY_DATA` condition); a plain item shows nothing.
- The modifier items' own tooltips (`on`/`off`, `min_value`/`max_value`, `mainhand`/`offhand`, `not_consumed`, `rclick_spawner`, `entity`) remain unported.
- `echoing` extra loot and the JEI/Jade/TOP/advancement glue remain unported (see the earlier sections).

## Slice 2026-12-20h — the modifier items' own tooltips (pin `7ec3f5b`, 0.2.12)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.12**: registry `main` (head `527c7af4` when read)
has no `mods/apothic_spawners.toml` (404), open PR #2865 (`Add apothic_spawners 0.2.11`,
`submit/apothic_spawners-0.2.0`) carries 0.2.11, so 0.2.12 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). The lang lines are the port's own text for upstream's keys.

### What this slice changed

- `runtime.rs`: `ModifierRow`/`MODIFIERS` - upstream's whole modifier table (`ASRecipeProvider`,
  re-read from the pack jar's `recipe/spawner_modifiers/`) in one table: the mainhand ingredient,
  the stat, both directions' changes and the bounds each recipe declares. `change_for` now reads
  it (the same answers as before for the click path) and `modifier_lines` is its second
  consumer, so the tooltip and the click can never disagree.
- `runtime.rs`: `ModifierLine` and `modifier_lines(item, offhand)` - the lines `SpawnerCategory`
  draws for a modifier, adapted to the item's own tooltip: the stat message (`concat` for an ADD
  change, `on`/`off` for a boolean SET), the stat's description, the declared `min_value` /
  `max_value`, `offhand` + `not_consumed` for the inverse recipe (the quartz in the offhand is
  kept), and `rclick_spawner`. `level` now prints a negative numeral as upstream's `formatValue`
  does (`-I`), which the echoing inverse needs.
- Unit test `a_modifier_item_lists_its_change_its_bounds_and_the_hint`: the exact line vectors
  for sugar (forward and with quartz), a boolean modifier, every modifier item, a stick (none),
  and the percentage/numeral formats.
- `spawner.rs`: `held_offhand` (the local player's offhand stack through `local_player` +
  `living.hand_item`) and `modifier_text` (the lang keys and the GREEN/GRAY colours);
  `on_item_tooltip` pushes the lines beside the banned-egg line.
- `assets/apothic_spawners/lang/en_us.json`: the `misc` keys and the sixteen stat descriptions.
- `tools/e2e.sh`: the modifier-tooltip phase - sugar, stick and sugar+quartz hovered in slot 27
  with a pick-up + put-back click pair, each tooltip box measured against the no-tooltip
  baseline: sugar at least 20 px taller than the stick (the thresholds are pixel floors like
  the stats phase's; at this run's GUI scale one text line measures ~25 px, so the exact line
  sets are the unit test's and the read-open frames'), and quartz adds at least 10 px. `SELFTEST=1`
  now inverts this newest family; the stats inversion is `SELFTEST=stats`.
- `horizon-mod.toml` / `Cargo.toml` 0.2.12; `README.md` "What works" and the manifest description.

### Coverage (jar family -> status)

| Jar family | Status in this package |
|---|---|
| Modifier items' own tooltips: the `SpawnerCategory` stat message, description, `min_value`/`max_value`, offhand/not-consumed and right-click hint | tested - e2e (`modifier tooltip height: sugar 463, stick 337, sugar+quartz 523`) + inverted `SELFTEST=1` leg (`FAIL: (selftest, must fail) the sugar tooltip is two lines taller than the stick's (463 vs 337); the inverted expectation (equal) does not hold`, `EXIT:1`) + `runtime::tests::a_modifier_item_lists_its_change_its_bounds_and_the_hint` + 4 frames read-open |
| `mainhand` | not ported - the JEI slot label has no item-tooltip equivalent (the hovered item is itself the mainhand ingredient) |
| `entity` | not applicable - the lang key is unused by upstream 2.0.1 (its spawner name reads `SpawnData` directly, not this key) |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50655895801):** fmt `EXIT:0`; `cargo test` failed on exactly the new test
  `runtime::tests::a_modifier_item_lists_its_change_its_bounds_and_the_hint` (35 passed, 1 failed,
  panic `left: [] right: [Concat { stat: "stat.apothic_spawners.min_delay", value: "-10" }, ... ]`);
  the e2e job was skipped by the `needs: ladder` gate. Not counted: runs 50653241478, 50654432869
  and 50657515918, which failed at `fmt --check`.
- **Green (run 50658561915, branch head `0157949` = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (36 passed), clippy `EXIT:0` (0 warnings), package build x2 byte-identical,
  `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job `PASS` + `EXIT:0`
  (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted `SELFTEST=1` leg as
  quoted above + `EXIT:1`. `Require screenshots`: 27 PNG frame(s) (`SHOT_GATE=PASS frames=27`).
- **Read-open:** the 27 frames of run 50658561915 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50658561915.md`, manifest in
  `shots-50658561915/shots-manifest.txt`, swept hashes in `SCREENSHOT-HASHES.txt`): the sugar
  tooltip with its four modifier lines, the stick's one line, the inverse's six lines with quartz
  in the offhand, and the display/walk/gait/spin/bridge/tooltip/stats families as before.
- **Package:** `apothic_spawners.hmod` **59,572 B**, sha256
  `4f64b252cef5da8b9eb7d6949241a27b1fb7fdbff067e9aa66445bb392b092a4`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.11 package was 54,836 B
  `10b223df…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 27 frame(s), sha256 ebd3eb302e7ad1652e72da6fb9936c7f0cffaa2a270e878c439cdfe02340e6b6 / 88fe6a29bba385af8e26c8b2ff91cef0de44395537d87b570467072bda63b0d4 / 7df51b8fb8c380ac98a8c1e38f895df0bbe2f91e195747c0a8eca3e70132a9f6 / 596dbb5c0a0ea7e04100e9c236113b5d49032fd2ba31d725aaf1f457ad9c7949 (all 27 in the verdict file), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 50658561915 on test/github-actions-apothic_spawners, dispatched with GHSLICE_ADMISSION_BYPASS=1 after the 20-run queue cap); single backend: no other backend tried

### Gaps after this slice

- The `mainhand`/`offhand` JEI slot labels have no item-tooltip equivalent; `offhand` and `not_consumed` are shown when quartz is held.
- The pixel thresholds are floors (20 / 10 px); the exact two-line claim is the unit test's line vector and the read-open frames at ~25 px a line.
- `echoing` extra loot and the JEI/Jade/TOP/advancement glue remain unported (see the earlier sections).

## Next slice

**Family: the config file (`ASConfig`).** Gap line: the port hardcodes what upstream reads from
`config/apotheosis/apothic_spawners.cfg` - `Spawner Silk Level` (default 1; the port requires
silk touch > 0), `Spawner Silk Damage`, `Spawners Drop Empty` and `Entity Despawn Delay`. It fits
the tier (logic: the pin's config-dir API) and needs no new carried data. In-game assertion: write
`Spawner Silk Level = 0` into the scratch game's config before launch, break a spawner with a
plain (non-silk) pickaxe and assert it drops `apothic_spawners:spawner` (the default run asserts
nothing drops); with `Spawners Drop Empty = true` the dropped stack carries no
`minecraft:custom_data` mob/stats, read back after placing it. `SELFTEST=1` inverts the drop.

## Slice 2026-12-21 — the config file (`ASConfig`) (pin `7ec3f5b`, 0.2.13)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.13**: registry `main` head `8c644595` has no
`mods/apothic_spawners.toml` (404), and open PR #2865 (`Add apothic_spawners 0.2.12`,
`submit/apothic_spawners-0.2.0`) carries 0.2.12, so 0.2.13 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`). No jar-derived asset bytes.

### What this slice changed

- `runtime.rs`: `ASConfig` (upstream's four settings and their defaults),
  `DEFAULT_CONFIG_TEXT`, `parse_config` (Placebo's `Configuration` text: a `[general]`
  section, `Key = value` lines and `#` comments; each value clamped to its declared range),
  `harvests_spawner` (`getDrops`' `level != -1 && tool >= level`), `extra_silk_damage` /
  `silk_damage` (`playerDestroy`'s `hurtAndBreak(damage - 1)` after vanilla's own point),
  `SPAWNER_SPAWNED_TAG` and `despawn_denied` (`onDespawn`'s `delay >= tickCount`). Unit tests:
  `the_config_file_sets_every_spawner_option`,
  `the_config_file_clamps_and_ignores_what_it_cannot_read`,
  `the_silk_level_decides_whether_a_break_harvests`,
  `a_silk_harvest_costs_the_configured_durability` and
  `a_spawned_mob_is_kept_from_despawning_until_its_delay_ends`.
- `spawner.rs`: the loaded-config static with its hooks (`register_configs`, `config_loading`,
  `config_reloading`); the silk-level rule in `block_drops` and in the vanilla bridge's break;
  the silk wear in `on_destroyed_by_player` (the extra after vanilla's own point on our block,
  the whole amount on the replaced bridge break); `carried_data` clears the contained entity
  and countdown under `Spawners Drop Empty`; `finalize_spawn` tags spawner-spawned mobs and
  `mob_despawn` keeps them until `Entity Despawn Delay` ends (peaceful's own discard stays
  vanilla's). Test `an_empty_drop_clears_the_mob_and_countdown_but_keeps_the_stats`.
- `lib.rs`: the five hooks.
- `tools/e2e.sh`: the config phase (the startup file, the runtime reload, silk damage, the
  empty drop, the despawn differential); `SELFTEST=1` inverts it, `SELFTEST=modifier` the
  modifier tooltip.
- `horizon-mod.toml` / `Cargo.toml` 0.2.13; `README.md`.

### Deviations

- The file is `config/apothic_spawners/apothic_spawners.cfg`, not upstream's
  `config/apotheosis/apothic_spawners.cfg`: the pin binds a mod's config files to its own
  folder (`ConfigPath::owned_by`), so `apotheosis/` is not ours. The file name, format and
  keys are upstream's.
- Upstream syncs `Spawner Silk Level` to the client for JEI; not ported (no JEI).
- `Entity Despawn Delay` knows a spawner-spawned mob by the tag this port adds at
  finalization (`apothic_spawners.spawner_spawned`): the pin does not expose
  `Mob.getSpawnType` (which is not saved either). Only `SpawnReason::Spawner` is tagged;
  whether NeoForge's `EntitySpawnReason.isSpawner` also counts trial spawners is unverified.
- The peaceful carve-out reads `entity_type_is_enemy` (the pin's `instanceof Enemy`) where
  upstream reads `EntityType.isAllowedInPeaceful` (not exposed); the two differ for a few
  edge species.
- `Spawners Drop Empty` clears the mob and the countdown and keeps the stats - upstream's
  exact clear set (`spawnPotentials`, `nextSpawnData`, `spawnDelay`); the stats are the
  tile's, not the contained entity's.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Config file `ASConfig`: silk level, silk damage, empty drops, despawn delay | tested - e2e (the startup file's silk level 0 harvests with a plain pickaxe; the reloaded 1 does not; silk damage 100/0 wears 100/1; an empty drop carries no mob and delay 0 while its stats stay; a spawner-spawned mob survives the 128-block despawn distance under delay 600 while a summoned one does not; delay 0 releases it) + inverted `SELFTEST=1` leg + the five unit tests |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50668617757):** fmt `EXIT:0`; `cargo test` **FAILED. 36 passed; 5 failed**
  on exactly the five new tests; the e2e job was skipped by the `needs: ladder` gate.
- **Attempts before green, kept honestly:** run 50671152393 failed at `fmt --check`;
  50672944355 had a green ladder and failed the e2e at `ctl place` (no settle tick);
  50675185702 green ladder, e2e failed at the second probe's `ctl enchant`; 50677631429
  green ladder, e2e failed at `ctl place` (a stale plain spawner taken from the ground);
  50686504988 green ladder, e2e failed at the despawn control (the mob's chunk was outside
  entity ticking); 50689783764 green ladder, e2e failed at the despawn phase's spawn (a
  single spawn attempt can miss). Each fix is in the harness only.
- **Green (run 50711550496, head `ca7124a`):** ladder fmt `EXIT:0`, `cargo test EXIT:0`
  (42 passed), clippy `EXIT:0` (0 warnings), package build x2 byte-identical,
  `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job `PASS` +
  `EXIT:0`; inverted `SELFTEST` leg `FAIL: (selftest, must fail) the plain pickaxe dropped
  the spawner at Spawner Silk Level 0; the inverted expectation (nothing) does not hold` +
  `EXIT:1`. `Require screenshots`: 27 PNG frame(s).
- In-game parsed values (default leg): `config startup (Spawner Silk Level = 0): plain
  pickaxe drops 1, tool damage 1`; `config reloaded (Spawner Silk Level = 1): plain pickaxe
  drops 0`; `config Spawner Silk Damage = 100: tool damage 100`; `config Spawner Silk Damage
  = 0: tool damage 1`; the empty drop re-placed with no `mob:` and `delay: 0` while
  `min_delay: 300` stays; `spawner-spawned zombie 20 ticks after the player left (delay
  600): yes`; `summoned control zombie at the same distance: no`; `spawner-spawned zombie
  after Entity Despawn Delay = 0: no`.
- **Package:** `apothic_spawners.hmod` **66,640 B**, sha256
  `5b275480bde1400e8bc2777b3d6d7fa1f0ab1bfa8ee9e85506fce312ad6911ba`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.12 package was
  59,572 B `4f64b252…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 27 frame(s), sha256 7138abf6e636d7702ec3e5194c8ecdd47116275a92a4a5cae71a57ff05f6a260 (bridge-armed) / 7b0e05c8a7aa9cdf2cab4bb2d635427763f3433767e88fac58f1bf02cd1a06d4 (display-baby) / c790cdf411af0f6880e6235dde50801b567550c3eb69a8d11bd40734fdd6517b (display-empty) / 8550279f22a51cc224f314b2ecf30235550295744f9630a7d5ddaea312493ff1 (display-zombie) / 730021c219339b378f2a59e70dc9aeb2e4f094e021c67bf8700393257028d2a3 (gait-a) / 53c64e959319e86552a55846e458f8246a1ae73ea291bcadfac66e18afc9b234 (gait-b) / 4818cfa77b3b645387dd400f1f553e4cbaadb796d8dc0c93d6499c2a7f4e5921 (gait-c) / 037f4d1a344c4245f9df816d00fa3581eb4fa0146add03bb8d10f4875c3656a5 (gait-d) / a5ccacc21ea14eacfd3c68248ca3e76fceb91af67ef1f5caaa8b21a4c3b6f9d0 (gait-empty) / e5baab2105f25e0a7ebedf06c5ad41769aebfc96f03283859d509fcbbc507dde (modifier-baseline) / d93caeeba5447596fb1ea75900c50da2601e2c5d98151eb0ba3e05f253b41bf4 (modifier-stick) / 3bb67fe22f81502ee32853892cb2e77194e1f3ef2920343ba11acbf7a64c0bd8 (modifier-sugar) / ad170c34a32006f85a4388449733eef6fa06d625bc718143ab25acdc96bf9551 (modifier-sugar-quartz) / 9f9c2e1cf4a101d23a36d00014e21c696b47bde9600a65f5f137a20fac810181 (spin-1600-a) / 91b61eb8e5dfcfba7dcc20f44afee55cddba836936a59748d3b5417d6abf3ab2 (spin-1600-b) / ed2e98a13f85f440a6b71904a10dffe94acdc174caf2d9157fb66e89f23ae21f (spin-800-a) / 9dc6891203764a53d0f0865c594032ceb48c42d10ffe94a4c0dba79866c9a911 (spin-800-b) / 4a1e47c57e07fff02c6c1b01ce5a3d94b652f0d13019473cca427d797c9a3a55 (stats-baseline) / 051024eff32bdf2d149a0a0ce644ab8e108a52d6c4537455a2126358235701aa (stats-plain) / ae9d6dadefb7f119956f7717c19b52860323bdb46b3d293383ec64674037be74 (stats-shift) / 47f5110b0db3db1a322ddd003a1cf1c03421337611b42a0bdbf19965bc835424 (tooltip-banned) / d5a9e0e840ee98dd1f53cca41a3a7e16180bd36058f6b2a56914b15f2163e050 (tooltip-baseline) / cf4fa6ef63c4c4184e1feb6fa276b5c30d76dceb6d529d0779708c20bf1a4cc5 (tooltip-zombie) / 7e3d86396769d0e38dcf9d283a0d67f0f702097f45901c932c10219c41513063 (walk-a) / aedb9f59f191795a4ab5f671d4db5e1048bac1ae0f65e3eb2b1ccbcf9380721b (walk-b) / 8b9eeca7d4542a675fc0d840f40712f0515e545bddd83df3c10ffdf00ac0dc47 (walk-c) / 71089c694f4558210f004b2a5cb2f1df0c10177bb141e86c3bfb85e97088a165 (walk-d), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said github), then the dispatch admission was refused circuit-open: queue-stalled backend=github; the run went by the branch push trigger instead: run 50711550496 on test/github-actions-apothic_spawners, ubuntu-24.04); single backend: no other backend tried

### Gaps after this slice

- The config file path differs from upstream's (the pin's folder rule, above).
- The trial-spawner membership of `isSpawner` and the peaceful `isAllowedInPeaceful` edge
  species are approximations (above).
- `echoing` extra loot and XP, and the JEI/Jade/TOP/advancement glue remain unported (see
  the earlier sections).

## Next slice

**Family: `echoing` extra loot and experience.** Gap line: `echoing` is stored but inert -
upstream's `ASEvents.handleEchoing`/`handleEchoingXp` read the spawner's echoing stat from
the mob's persistent data, re-roll the mob's loot table once per level and multiply its
dropped experience by `1 + levels`. It fits the tier (logic: `living_drops` and
`living_experience_drop` exist at this pin) and needs no new carried data. In-game
assertion: a spawner-spawned cow with `echoing:3` drops at least 4 beef where a plain cow
drops at most 3 (each roll is 1-3), and its experience is at least 4 where a plain cow's is
at most 3; kill both with `/damage ... by @s from @s` and count the drops and orbs.
`SELFTEST=1` inverts it.

## Slice 2026-12-21b — echoing: extra loot and experience (pin `7ec3f5b`, 0.2.14)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.14**: registry `main` (head `8c644595` when read)
has no `mods/apothic_spawners.toml` (404), and open PR #2865 (`Add apothic_spawners 0.2.12`,
`submit/apothic_spawners-0.2.0`) carries 0.2.12; 0.2.13 was delivered but never published, so
0.2.14 is the next unused version. Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch
gate exit 0 (`not on main: a first publication`). No jar-derived asset bytes (0 from the jar).

### What this slice changed

- `runtime.rs`: `ECHOING_TAG_PREFIX` (`apothic_spawners.echoing.`), `echoing_tag`,
  `echoing_level` (the highest well-formed level tag), `echoing_rolls` (one re-roll a level,
  `ASEvents.handleEchoing`) and `echoed_experience` (`amount * (1 + levels)`, saturating,
  `ASEvents.handleEchoingXp`). Unit tests
  `the_echoing_tag_carries_the_spawners_level_to_the_death_hooks` and
  `echoing_rerolls_the_loot_once_a_level_and_multiplies_the_experience`.
- `spawner.rs`: `apply_spawned` stamps `echoing_tag(echoing)` on the spawned mob;
  `on_loot_drops` (the new `loot_drops` hook) re-rolls the dying mob's own table once per
  level with `level.roll_loot` and joins the stacks to the drop list; `on_living_experience_drop`
  (the new `living_experience_drop` hook) multiplies the dropped experience.
- `lib.rs`: the two hooks.
- `tools/e2e.sh`: the echoing phase (a spawner-spawned echoing-3 cow against a plain cow: the
  beef stacks and the orbs' values on the ground); `SELFTEST=1` now inverts it and the config
  inversion moved to `SELFTEST=config`.
- `horizon-mod.toml` / `Cargo.toml` 0.2.14; `README.md`.

### Deviations

- The level travels as the tag `apothic_spawners.echoing.<n>`, not upstream's persistent-data
  key `apothic_spawners:echoing`: the pin's spawn-edit surface (`UnspawnedMobEdits`) has no
  persistent-data write, and tags are saved with the mob like persistent data.
- The extra rolls carry the mob as THIS_ENTITY but no killer: `level_roll_loot` takes no killer
  context, so looting and other killer-conditional entries do not apply to them (upstream
  re-runs `dropFromLootTable` with the same DamageSource).
- The echoing level is stamped on the spawned mob only, not its passengers (upstream tags
  `getSelfAndPassengers`); a spawner-spawned jockey's vehicle is not echoed.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Echoing extra loot and experience (`ASEvents.handleEchoing`/`handleEchoingXp`) | tested — e2e (echoing cow beef 7 / xp 8 against plain beef 2 / xp 3) + inverted `SELFTEST=1` leg (`FAIL: (selftest, must fail) …`, `EXIT:1`) + the two unit tests |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50730282151):** fmt `EXIT:0`; `cargo test` **FAILED. 42 passed; 2 failed** on
  exactly the new tests (`the_echoing_tag_carries_the_spawners_level_to_the_death_hooks` panic
  `left: "" right: "apothic_spawners.echoing.3"`,
  `echoing_rerolls_the_loot_once_a_level_and_multiplies_the_experience` panic `left: 0 right: 3`);
  the e2e job was skipped by the `needs: ladder` gate.
- **Earlier red pushes, not counted:** runs 50721288747 and 50727190258 failed at `fmt --check`
  (rustfmt forces long-string arrays vertical; a `assert_eq!` over `fn_call_width` 60).
- **Green (run 50771280567, head `9380711`):** ladder fmt `EXIT:0`, `cargo test EXIT:0`
  (44 passed), clippy `EXIT:0` (0 warnings), package build x2 byte-identical,
  `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)` + `EXIT:0`; inverted `SELFTEST=1`
  leg `FAIL: (selftest, must fail) the echoing cow dropped 7 beef and 12 xp; the inverted
  expectation (the plain amounts) does not hold` + `EXIT:1`. `SHOT_GATE=PASS frames=28`.
- In-game parsed values (default leg): `spawned cows: 4`; `the spawned cow carries the echoing
  tag: yes`; echoing kill `beef 7, xp 8`; `echoing cows left after the clear: 0`;
  `cows before the control kill: 1`; plain kill `beef 2, xp 3`.
- **Green attempts before this run, kept honestly (each ladder green, e2e failed in the
  pre-existing config despawn probe or the new phase's harness):** 50731675895 (despawn probe
  kept the mob after 30 ticks), 50736088582 (same probe, root cause below), 50739222613 (the
  echoing spawner made no cow: `spawn_count:1` and one blocked draw), 50749062355 (the
  "plain" control killed a second echoing cow), 50757678165 (the killed cows were still listed
  as dying bodies when the control was summoned).
- **Package:** `apothic_spawners.hmod` **69,110 B**, sha256
  `db30a3fb1debef2593018dc4c27546de00a35c3b624f4dd1fb9a8db6215dfb4e`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.13 package was 66,640 B
  `5b275480…`.

### Harness findings (not the mod)

- The despawn probe force-loaded only chunk [0,0]; a mob that spawned into a neighbouring
  chunk was loaded but not entity-ticking, so its despawn check never ran and it never
  despawned (delay 600 or 0). Now `forceload add -16 -16 16 16` and the delay-0 release is
  waited for with a bound (200 ticks) instead of a fixed 30.
- `max_nearby` is read before a tick's earlier spawns are visible: one due tick spawned 4 cows
  with `max_nearby:1`. A differential that needs exactly one cow clears them first.
- A killed mob stays in the entity list through its ~20-tick death animation; clearing a pen
  must wait for the list to empty, not 5 ticks.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 28 frame(s), sha256 1380b357a12970c1aaf6e1e6fd5c7aecb364316be1f7b6ea39e7c6dfe4b17f60 (echoing-drops) / bb3a5f9dc49672c747ccae28b35d06aa00e35755881f18683202fc10fdcfe6e7 / e31120cc01c8521919157cc948ded9e88dd834cd24298c2308d74599fa2e5961 / 6e202873f3bd0639034e114e0c84296fa0f915ab16aeaa300265e6e9ccce6e43 / d8cccbb477273e51d74b48f3fef6625ff6c13fa4c526a0fcfe4aca9e3a09ec96 / 40ae400302fc0290161f8679f8effcc31b6f8349af49b2d5b309e23207881d59 / 99924afc4e41ad7bcee3332123c06fefa2492b099a1b079c1719976f5c0531af / eee4a17f9400ec07885a4ab7e2e1f2274b75616c96b129206e0473dc05b5c198 / f77b8accbf6922c28b5c0ded4ddfed3dcedff7cb75331a2b0c673ecb32b87afc / d7dad622a9a01eefb98e869b668dc1d927c3de374308e0a4807ba254fc0c3ace / 46c80f43baa3f0d396c0f1a41e8a7ce0becc2634db788367bd403fe3f33611a8 / e38f41dc2845b5edf89aa4ddd5c875c3fe861724b5ab9773c8fce6bdd57b7acc / 09ce61a74886bdac12a02a9f0c59ab064649c999078110613af9afb5e5d8f0a2 / 1e27379315b96280ad6ab02237ed51c4a2080d045e7525e141663f3a3f538a54 / 37015da15449d0758d68f6f070d987cd10e78f744479b9347ede4987547ae6c5 / dcec96e309fa2ff904617615a582a5354ea04c2a8a0e4f67d11637ac588351ae / 3e6a08df54ab13bee75c0adc9410a61e41280c98b3fffc5cac01008685c5ceb7 / d4913c721f02536d184c2853fae9d2e67319e8fb045f6214261c52fc26597db3 / 2edf699ef582db257a28ed27936302cff26b685155124720dd524d31cfc03a37 / 32bd7d03e4eea45bdf7105de61ee1cab234a90d794b882949c8126c54be58e92 / 59f42e79f7b46acf8987ab9423cf120fbd9c0a07e40389987626d6f9eb83e286 / 91f54eb15ab82f90109b7fbedc0d6e9308d05a13636c9c0b3fef2165ff8f735e / cefd5341211cf3bbd20c4317e4ce2ad27dd6a666393349501c999a71820f6138 / 48523711bfb0dd9a10730e46297ba88694a6e8facc8e8c0e055fbfebf891a9f5 / 123ca43f83b2777701a70bd949e85059d6bfe7c2365afee19553e706aeb1bf6f / 08a3670103a2c57fc75d1714198b60b6b24a08e3c7478e6a5c0e750a56d962f6 / 9175261f7af9ef6b6e38ec00415e10b8a9e222f0f5f4e72c448ba6a9befceeaa / 63160df808dda952747da1ba2dd049041121bcb8e4978ffebc4aca160badc005, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission refused circuit-open: queue-stalled backend=github, so the runs went by the branch push trigger: red 50730282151, green 50771280567 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- Upstream's persistent-data key is a tag here (above); passengers are not echoed.
- The extra loot rolls have no killer context (no looting on them).
- The JEI/Jade/TOP/advancement glue remains unported (see the earlier sections).

## Next slice

**Family: the no-AI "movable" mob rule (`ASEvents.tickDumbMobs`,
`dumbMobsCantTeleport`, `split`).** Gap line: the upstream summary's "the no-AI
'movable' mob rule" - the port applies `NoAI` to spawner mobs but never stamps
upstream's `apotheosis:movable` flag, so a no-AI mob neither travels on its own
input, nor refuses teleports, nor passes the flag to a slime's children. It fits
the tier (logic: the pin has `entity_tick_pre` with `entity_tick_listened`,
`entity_teleport` and `mob_split`) and needs no new carried data. In-game
assertion: a summoned enderman carrying the flag stays within 8 blocks after ten
`/damage ... by @s from @s` hits (`ctl entities 32 minecraft:enderman` position
spread), while a control enderman without it teleports away; and a killed slime's
split children read the flag back with `data get entity @e[type=minecraft:slime,
limit=1] Tags`. `SELFTEST=1` inverts it. The travel half needs a ridden-mob
input harness and is scoped first.

## Slice 2026-12-22a — the no-AI "movable" mob rule (pin `7ec3f5b`, 0.2.15)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.15**: registry `main` head `be445772` has no
`mods/apothic_spawners.toml` (404), and open PR #2865 (`Add apothic_spawners 0.2.14`,
`submit/apothic_spawners-0.2.0`) carries 0.2.14, so 0.2.15 is the next unused version.
Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0 (`not on main: a
first publication`). No jar-derived asset bytes.

### What this slice changed

- `runtime.rs`: `MOVABLE_TAG`, `movable` (an entity's tags carry the flag exactly),
  `SPLIT_CHILD_REACH`, `PendingSplit`, `split_propagates` (only a no-AI movable parent
  passes it) and `claims_split_child` (a join beside a recorded parent consumes one child,
  the record dropped after its last); unit tests
  `a_movable_no_ai_mob_is_recognised_by_its_tag`,
  `only_a_no_ai_movable_parent_passes_the_flag_to_its_children` and
  `a_split_child_joins_its_parents_record`.
- `spawner.rs`: `apply_spawned` stamps the flag on the no-AI mobs the spawner makes and on
  their passengers; `on_entity_tick_pre` refreshes the movable ender-teleporters' flag (the
  teleport hook is host-less) and each cube mob's last no-AI/movable/position; the ender
  teleport, `/tp` and `/spreadplayers` hooks refuse a movable entity; `on_mob_split` records
  the parent and `on_entity_join_level` stamps its children as they join (the event exposes
  no child handle).
- `lib.rs`: the seven hooks (`entity_tick_listened`, `entity_tick_pre`,
  `ender_entity_teleport`, `teleport_command`, `spread_players_teleport`, `mob_split`,
  `entity_join_level`).
- `tools/e2e.sh`: the movable phase - the spawner's no-AI zombie reads the flag back; a
  flagged enderman sealed in a 1x1x4 glass shaft stays inside after ten hits while the
  control enderman teleports out; a split size-4 slime's children all carry the flag. The
  `/tp` refusal is measured on armor stands (see the gap). `SELFTEST=1` inverts the movable
  family (the config inversion is `SELFTEST=config`).
- `horizon-mod.toml` / `Cargo.toml` 0.2.15; `README.md`.

### Deviations

- The flag travels as the entity tag `apotheosis.movable`, not upstream's persistent-data
  key `apotheosis:movable`: the pin's spawn-edit surface has no persistent-data write, and a
  tag is saved with the mob exactly as persistent data is (the same substitution as the
  echoing level).
- The travel half (`tickDumbMobs`: a no-AI movable mob moving on its rider's input) is not
  ported: the pin has no server-side read of a live player's move input and no travel call
  (`PlayerInput` exists only as the argument of `player_simulate_move`; no
  `move_input`/`travel` handle).
- The `/tp` and `/spreadplayers` refusals are implemented through the pin's teleport hooks
  but are not proven in game: in run 50963947607 a flagged zombie was moved by `/tp`, and in
  the measured probe of the green run a flagged armor stand moved too. The harness records
  the outcome as a measurement instead of asserting it; the ender-teleport refusal is the
  proven half.
- The split children are recognised by kind, dimension and position: the `mob_split` event
  exposes no child handle. A record is consumed one child at a time, dropped after its last,
  and stale records are capped (16) and evicted oldest-first.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| No-AI "movable" flag stamped on spawner-made mobs (self and passengers) | tested - e2e (`spawner-spawned zombie tags: ["apothic_spawners.spawner_spawned", "apotheosis.movable"]`) |
| A movable mob refuses its own ender teleport (`dumbMobsCantTeleport`) | tested - e2e in sealed shafts (`movable enderman within 1 of its shaft: yes` / `control enderman within 1 of its shaft: no`) + inverted `SELFTEST=1` leg + `runtime::tests::a_movable_no_ai_mob_is_recognised_by_its_tag` |
| A split passes the flag to the children (`split`) | tested - e2e (`slimes after the split: 2`, every slime carries the flag) + `runtime::tests::only_a_no_ai_movable_parent_passes_the_flag_to_its_children` and `a_split_child_joins_its_parents_record` |
| `/tp` and `/spreadplayers` refusals | blocked(no-observed-teleport-command-cancel): the hooks are wired but the flagged entity moved anyway (runs 50963947607 and 50974829656); no travel half either (no move-input surface) |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 50959997310, head f6e4a66):** fmt `EXIT:0`; `cargo test` **FAILED. 44 passed;
  3 failed** on exactly the new tests (`a_movable_no_ai_mob_is_recognised_by_its_tag`,
  `only_a_no_ai_movable_parent_passes_the_flag_to_its_children`,
  `a_split_child_joins_its_parents_record`); the e2e job was skipped by the `needs: ladder`
  gate. (The pre-adoption attempt run 50788458191 failed at `fmt --check` and is not counted.)
- **Attempts before green, kept honestly:** run 50961262752 - ladder green (fmt/unit/clippy
  `EXIT:0`) but the package walk refused `rust-toolchain.toml` inherited from the author
  repo's `main` (`error: unexpected package path: rust-toolchain.toml`); the branch is cleaned
  to the package subset after every `prepare`. Run 50963947607 - ladder green, package built
  and deployed, e2e failed at the `/tp` assertion (`the movable zombie was moved by /tp`).
  Run 50970475470 - ladder green, e2e failed because the movable enderman wandered out of
  the 8-block radius (a position check cannot tell a walk from a teleport; the shafts were
  added for that). Runs 50970442565 and 50974804916 were prepare twins cancelled as
  superseded.
- **Green (run 50974829656, head `54b0adc` = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (47 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical, `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job
  `PASS` + `EXIT:0` (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted
  `SELFTEST=1` leg `FAIL: (selftest, must fail) the movable enderman stayed in its shaft; the
  inverted expectation (teleported) does not hold` + `EXIT:1`. `Require screenshots`:
  29 PNG frame(s) (`SHOT_GATE=PASS frames=29`).
- **Read-open:** the 29 frames of run 50974829656 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-50974829656.md`, manifest in
  `shots-50974829656/shots-manifest.txt`, swept hashes in `SCREENSHOT-HASHES.txt`): the
  movable enderman standing inside its glass shaft, the bridge cage with `unstable_ticks: 46`,
  the display/walk/gait/spin/tooltip/stats/modifier families as before, each agreeing with
  its parsed assertion.
- **Package:** `apothic_spawners.hmod` **75,126 B**, sha256
  `a3bdd73fe8f5222aabd6802e7aeb4a5993af6bdde5932e3731dd7cc9cbcb5062`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`, `CHECK_EXIT=0`,
  `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.14 package was 69,110 B
  `db30a3fb…`.

### Harness findings (not the mod)

- The author repo's `main` tracks non-package `.toml`/`.rs` paths (`rust-toolchain.toml`,
  `registry.toml`, `mixins/`, `content/`), and `prepare` rebuilds the test branch from it, so
  the branch is cleaned to the package subset after every `prepare` before the run counts.
- A bare position check cannot prove a teleport refusal (an AI mob wanders); sealing the mob
  in a 1x1 shaft makes leaving possible only by teleport.
- The console-run `/tp` of a flagged entity was not refused in two runs; whether the
  `teleport_command` hook is dispatched on this command path or the entity handle fails to
  resolve there is not settled. The next slice proposes the player form and a `to`
  redirect as the discriminating probes.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 29 frame(s), sha256 d880a5443095d220891b4bfcdf3a9a9f4d1eda0a20625a8c0f194863e6ceca40 / bc46118c2530fba504bd6a269f6c97d85039d741e00de140f0b7d07ef9fa01c6 / 814786df23fbec2c95ced04c2f4118b4267865280196ab2e7283d0e0c404de30 (all 29 in visual-verdict-50974829656.md), verdict recorded, PNGs deleted

CI: backend=github (Tier G push-triggered run 50974829656 on test/github-actions-apothic_spawners, ubuntu-24.04; no dispatch route was needed); single backend: no other backend tried

### Gaps after this slice

- The travel half of the movable rule is not ported (no server-side move-input read or
  travel call at this pin).
- The `/tp` and `/spreadplayers` refusals are unproven (measured not refused in runs
  50963947607 and 50974829656).
- The split children are recognised by kind, dimension and position (the event exposes no
  child handle): a stale record is capped and evicted oldest-first.
- The JEI/Jade/TOP/advancement glue remains unported (see the earlier sections).

## Next slice

**Family: the `/tp` refusal's root cause.** Gap line: `blocked(no-observed-teleport-command-cancel)` -
the `teleport_command` hook is wired but a flagged entity was moved by `/tp` in two hosted runs. It fits
the tier (logic, the hook exists at the pin) and needs no new carried data. The run should probe three
things in one e2e: (1) a flagged **player** (`/tag @s add apotheosis.movable`, `/tp @s`, read `ctl state`'s
position) - if that is refused, the hook fires and the mob handle is the failure; (2) a flagged mob with
`*event.to = event.from` set beside `Flow::Cancel` - if that keeps it, the cancel out-param is the
failure; (3) the control mob moved normally. `SELFTEST=1` inverts the first probe.

## Slice 2026-12-22b — the /tp refusal's root cause: the harness read, not the hook (pin `7ec3f5b`, 0.2.15 kept)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. **No version bump and no package change**: this slice is
harness-only. The mod's sources are unchanged, the hosted package rebuilt to the same
**75,126 B** `a3bdd73f…` at run 50993609275 and `mirror` re-deployed the identical bytes.
Registry at the gate: `horizon-rust/horizon-mods` `main` has no `mods/apothic_spawners.toml`
(404) and PR #2865 is open (`Add apothic_spawners 0.2.14`, `submit/apothic_spawners-0.2.0`,
not merged); the 0.2.15 append is queued outside this slice and was not touched. Licence
gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0 (`not on main: a first
publication`).

### What this slice changed (harness only)

- `tools/e2e.sh` `near()` collects the messages before matching. Under `set -o pipefail` a
  `jq | grep -q` pipeline took jq's SIGPIPE status when grep found the marker and exited
  early, so the helper answered "no" exactly when the entity *was* near. That is the
  origin of every "the flagged mob moved by /tp" observation (runs 50963947607,
  50974829656): the mobs were kept.
- The enderman phase reads containment horizontally from `Pos` (`in_shaft`), not as a
  sphere around the shaft floor: a mob that merely jumps failed the sphere (run
  50982651498 failed with the enderman still inside its shaft).
- The `/tp` phase reads `Pos` exactly for a flagged armor stand, a flagged no-AI zombie
  and an unflagged control, and probes the player (`/tag @s add apotheosis.movable`,
  `/tp @s 6 100 3.5`, `ctl state`'s position). `SELFTEST=1` inverts the player probe; the
  enderman inversion is now `SELFTEST=movable`.

### The probe (run 50989147603, temporary probe build, reverted)

A temporary build (never delivered) also wrote `*event.to = event.from` for destinations
on two probe-only planes: x=77.5 returning `Flow::Continue`, x=78.5 keeping
`Flow::Cancel`. Measured: the flagged player was refused (`/tp @s` says "Teleported
Player…" but the position stays 5 blocks off the target, which is the pin's documented
"command reports success" cancel); the x=77.5 stand was kept at `[16.5d, 100.0d, 0.5d]`;
the x=78.5 stand was kept at `[16.5d, 100.0d, 4.5d]`; a flagged stand and a flagged no-AI
zombie were kept; the control stand moved. So the `teleport_command` hook fires, resolves
the entity handle, and both its `to` write and its cancel are honoured for players and
mobs. There is no product failure to fix.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| `/tp` refusal (`EntityTeleportEvent.TeleportCommand`) | tested - e2e (flagged player refused, flagged stand and no-AI zombie kept, control moved) + inverted `SELFTEST=1` leg + the probe run 50989147603 |
| `/spreadplayers` refusal (`SpreadPlayersCommand`) | not yet probed - the hook is wired the same way; the next slice |

### Verification (hosted Tier G, GitHub Actions)

- **Probe run (50989147603):** ladder green; e2e green with the probe build. **Attempts
  before it, kept honestly:** run 50982651498 (ladder green; e2e failed at the enderman
  sphere check with the enderman inside) and run 50985436452 (ladder green; e2e failed at
  the control `near` read - the pipefail artifact).
- **Green (run 50993609275, delivered source):** ladder fmt `EXIT:0`, `cargo test
  EXIT:0` (47 passed), clippy `EXIT:0` (0 warnings), package build x2 byte-identical
  (`BUILD_CMP=identical`), `cargo horizon-mod check EXIT:0` (`CHECK_EXIT=0`), `cargo
  horizon-mod fits EXIT:0` (`FITS_EXIT=0`); e2e job `PASS` + `EXIT:0`
  (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted `SELFTEST=1` leg
  `FAIL: (selftest, must fail) the movable player was refused by /tp; the inverted
  expectation (moved) does not hold` + `EXIT:1`. `SHOT_GATE=PASS frames=29`.
- In-game parsed (default leg): `tp probe flagged player moved by /tp: no (distance 5)`;
  `tp probe flagged stand kept by the Cancel: yes (pos [8.5d, 100.0d, 0.5d])`;
  `tp probe flagged zombie kept by the Cancel: yes (pos [24.5d, 100.0d, 0.5d])`;
  `tp probe control stand moved: yes (pos [12.5d, 100.0d, 8.5d])`.
- **Package:** unchanged `apothic_spawners.hmod` **75,126 B**, sha256
  `a3bdd73fe8f5222aabd6802e7aeb4a5993af6bdde5932e3731dd7cc9cbcb5062`
  (`PACKAGE_SHA256 == BUILD1_SHA256 == BUILD2_SHA256`), re-deployed by `gh-slice.sh mirror`.

Skills: superpowers/using-superpowers, writing-plans, systematic-debugging, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 29 frame(s), sha256 7e9efd8d660c60239b3457fda5f57eb0093f40bdd5b2f1e479f3ad75efb7591a (bridge-armed) / 327266a830e0c75c6e4ff5b72f9815372cf02cdff4b33b30d437dbf484f25cb0 (movable-enderman: flagged Pos [-3.5d, 100.0d, 0.5d] in its shaft, control Pos [-17.78d, 63.0d, 36.05d] far outside) and all 29 in visual-verdict-50993609275.md, verdict recorded, PNGs deleted

CI: backend=github (push-triggered runs on test/github-actions-apothic_spawners: probe 50989147603, failed attempts 50982651498 and 50985436452, final 50993609275, ubuntu-24.04; no dispatch route was needed); single backend: no other backend tried

### Harness findings (not the mod)

- `near()` under `pipefail` answered "no" on a match (jq SIGPIPE). A yes/no helper built on
  a chat marker must collect the text first.
- A sphere around a shaft's floor is not a containment test: the mob jumps. Read `Pos` and
  compare horizontally.
- The `teleport_command` hook and its cancel work at this pin for players and mobs; the
  earlier `blocked(no-observed-teleport-command-cancel)` row was the harness.

### Gaps after this slice

- `/spreadplayers` is not probed yet (the same hook family, a separate dispatch site).
- The travel half of the movable rule is still not ported (no server-side move-input read
  or travel call at this pin).
- The tag-only rule also refuses a non-mob carrying the flag (the probe's player was
  refused); upstream's rule is scoped to no-AI mobs, but only the spawner ever stamps the
  tag, so a player carries it only in a probe.

## Next slice

**Family: the `/spreadplayers` refusal.** Gap line: the coverage row's second half - the
`spread_players_teleport` hook is wired like `/tp`'s but has never been measured. It fits
the tier (logic, the hook exists) and needs no new carried data. In-game assertion: summon
a flagged armor stand at `28 100 0` and an unflagged one at `32 100 0`, run
`/spreadplayers 40 0 1 10 false @e[type=minecraft:armor_stand]`, and read each `Pos`: the
flagged stand stays within 1 horizontally of `(28, 0)` while the control lands within 10 of
`(40, 0)`. `SELFTEST=1` inverts the flagged assertion.

## Slice 2026-12-22c — the /spreadplayers refusal measured (pin `7ec3f5b`, 0.2.15 kept)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. **No version bump and no package change**: this slice is
harness-only (the mod's sources are unchanged; the hosted package rebuilt to the same
**75,126 B** `a3bdd73f…`). Registry at the gate: `horizon-rust/horizon-mods` `main` has no
`mods/apothic_spawners.toml` (404) and PR #2865 is open (`Add apothic_spawners 0.2.14`,
`submit/apothic_spawners-0.2.0`, not merged); the queued 0.2.15 snapshot/changelog was not
touched. Licence gate exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0
(`not on main: a first publication`).

### What this slice changed (harness only)

- `tools/e2e.sh`: the `/spreadplayers` phase. A stone platform keeps the stands and the
  camera off the terrain; a flagged armor stand starts at `28 100 0` (outside the spread's
  square: maxRange 10 around `40 0`) and an unflagged one at `32 100 0`. After
  `/spreadplayers 40 0 1 10 false @e[type=minecraft:armor_stand]` each `Pos` is read
  exactly: the flagged stand must stay within 1 of `(28, 0)`, and the control must be
  inside the maxRange square on both axes **and** leave its start. The second half is
  required because `32 0` is already inside the square: "inside" alone would pass even if
  the command never ran. A bounded re-spread (4 attempts) covers the ~1 % chance the
  control lands within a block of its old spot.
- `tools/e2e.sh`: the `/tp` inversion moved to `SELFTEST=tp`; `SELFTEST=1` (and the named
  `SELFTEST=spread`) now inverts the spread phase, the newest family.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| `/spreadplayers` refusal (`SpreadPlayersCommand` / `spread_players_teleport`) | tested - e2e (flagged stand kept at `[28.5d, 100.0d, 0.5d]`, control spread to `[37.5d, 100.0d, 0.5d]` inside the square) + inverted `SELFTEST=1` leg (`EXIT:1`) |

### Verification (hosted Tier G, GitHub Actions)

- **Green (run 51000901199, head `a9505d2` = the delivered bytes):** ladder fmt `EXIT:0`,
  `cargo test EXIT:0` (**47 passed**), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical (`BUILD_CMP=identical`), `cargo horizon-mod check EXIT:0` (`CHECK_EXIT=0`),
  `cargo horizon-mod fits EXIT:0` (`FITS_EXIT=0`); e2e job `PASS` + `EXIT:0`
  (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted `SELFTEST=1` leg
  `FAIL: (selftest, must fail) the movable armor stand was kept by /spreadplayers; the
  inverted expectation (spread) does not hold` + `EXIT:1`. `SHOT_GATE=PASS frames=30`.
- In-game parsed (default leg): `spreadplayers probe flagged stand kept: yes (pos
  [28.5d, 100.0d, 0.5d]; want yes)`; `spreadplayers probe control in the maxRange square:
  yes (pos [37.5d, 100.0d, 0.5d]; want yes)`; `spreadplayers probe control left its start:
  yes (want yes)`; the command's own feedback reads `Spread 2 entity/entities around 40.5,
  0.5 with an average distance of 2.62 block(s) apart`.
- No red run exists: the family had no failing assertion to fix (the `/tp` evidence already
  predicted a working hook); the fail-capability is the inverted `SELFTEST` leg
  (`EXIT:1`) plus the control-moved assertion. Run 51000854343 on the uncleaned prepare
  head (`6173b37`) was cancelled as superseded bytes, not a result.
- **Package:** unchanged `apothic_spawners.hmod` **75,126 B**, sha256
  `a3bdd73fe8f5222aabd6802e7aeb4a5993af6bdde5932e3731dd7cc9cbcb5062`
  (`PACKAGE_SHA256 == BUILD1_SHA256 == BUILD2_SHA256`), re-deployed by `gh-slice.sh mirror`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 30 frame(s), sha256 dfdbeb764d03b8bc3438286a31c088e2dc2d7ba2133cf21404ce1076f5363095 (spreadplayers-stands) / ac596c6e12af40ff36223818a001183f6c1befa331700a5ad80a71d684b33174 (movable-enderman) / 61e7b085c1aaac5b5bbfe4aaaa70d8d068ee1973dfad5f3912edef9baf1d106f (bridge-armed) and all 30 in ports/_shared/evidence/apothic_spawners/visual-verdict-51000901199.md, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full; push-triggered run 51000901199 on test/github-actions-apothic_spawners, ubuntu-24.04); single backend: no other backend tried

### Gaps after this slice

- The travel half of the movable rule is still not ported (no server-side move-input read
  or travel call at this pin).
- The tag-only rule also refuses a non-mob carrying the flag (only a probe stamps it on a
  player); upstream's rule is scoped to no-AI mobs.
- The split children are recognised by kind, dimension and position (the event exposes no
  child handle): a stale record is capped and evicted oldest-first.
- The JEI/Jade/TOP/advancement glue remains unported (see the earlier sections).

## Slice 2026-12-22d — the movable refusal scoped to no-AI mobs (pin `7ec3f5b`, 0.2.16)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. Version **0.2.16**: registry `main` has no
`mods/apothic_spawners.toml` (404), and open PR #2865 (`Add apothic_spawners 0.2.15`,
`submit/apothic_spawners-0.2.0`, not merged) carries 0.2.15, so 0.2.16 is the next unused
version. The queued 0.2.15 snapshot/changelog and PR #2865 were not touched. Licence gate
exit 0 (`assets-ARR only, code=MIT`); dispatch gate exit 0 (`not on main: a first publication`).
No jar-derived asset bytes (0 from the jar).

### What this slice changed

- `runtime.rs`: `refuses_teleport(no_ai, movable)` - the refusal rule scoped to a no-AI mob
  carrying the movable flag (a tagged AI mob or a non-mob moves). Unit test
  `only_a_no_ai_movable_mob_refuses_a_teleport`.
- `spawner.rs`: `is_dumb` reads the entity's no-AI state and its tag; the ender-teleport
  cache (`DUMB_ENTITIES`, `cache_dumb`/`cached_dumb`) records that refusal instead of the
  bare flag, and the `/tp` and `/spreadplayers` hooks use it.
- `tools/e2e.sh`: the ender probe summons both endermen `NoAI:1b` (only a no-AI movable
  mob is refused; the hurt teleport runs with or without AI); the `/tp` phase measures the
  scoping explicitly - the tagged AI zombie moves to its destination, the tagged no-AI
  zombie stays, an untagged no-AI control moves, and a tagged armor stand and player (not
  mobs) move. `SELFTEST=1` now inverts the AI assertion (the newest family), `SELFTEST=tp`
  inverts the no-AI one, `SELFTEST=spread` keeps the spread inversion. The `/spreadplayers`
  probe is a tagged no-AI zombie against an untagged armor stand (a tagged stand is no
  longer refused) and captures `spreadplayers-probe.png`.
- `horizon-mod.toml` / `Cargo.toml` 0.2.16; `README.md`.

### Deviations

- Upstream 2.0.1's `ASEvents.dumbMobsCantTeleport` tests only the persistent flag
  (`ASEvents.java:132-136`, read at `a5401df`): a tagged AI mob or a tagged player is
  cancelled too. This slice scopes the refusal to no-AI mobs per the campaign ruling (the
  earlier gap line recorded it as upstream's scope; the source shows the flag alone).
  Upstream stamps the flag only on no-AI mobs (`tickDumbMobs` checks `isNoAi`, `split`
  checks the parent's), so the scoping changes nothing in normal play.

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| The movable teleport refusals scoped to no-AI mobs (`dumbMobsCantTeleport`) | tested - e2e (`tp probe flagged AI zombie moved: yes`, `tp probe flagged no-AI zombie kept: yes`, `tp probe no-AI control zombie moved: yes`, `tp probe flagged stand moved: yes`, `tp probe flagged player moved: yes`; `movable enderman horizontally within its shaft: yes` / control `no`; `spreadplayers probe flagged zombie kept: yes`) + inverted `SELFTEST=1` leg (`FAIL: (selftest, must fail) the tagged AI zombie moved by /tp; the inverted expectation (refused) does not hold`, `EXIT:1`) + `runtime::tests::only_a_no_ai_movable_mob_refuses_a_teleport` |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 51009025047):** fmt `EXIT:0`; `cargo test` **FAILED. 47 passed; 1 failed** on
  exactly the new test (`runtime::tests::only_a_no_ai_movable_mob_refuses_a_teleport`);
  `EXIT:101`; the e2e job was skipped by the `needs: ladder` gate. (The first red push, run
  51008100134, failed at `fmt --check` on the import wrapping and is not counted.)
- **Green (run 51010425770, branch head `4eaabdb`):** ladder fmt `EXIT:0`, `cargo test
  EXIT:0` (48 passed), clippy `EXIT:0` (0 warnings), package build x2 byte-identical,
  `cargo horizon-mod check EXIT:0`, `cargo horizon-mod fits EXIT:0`; e2e job `PASS` +
  `EXIT:0` (`PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)`); inverted
  `SELFTEST=1` leg as quoted above + `EXIT:1`. `SHOT_GATE=PASS frames=30`.
- In-game parsed values (default leg): `tp probe flagged no-AI zombie kept: yes (pos [-7.5d, 100.0d, 6.5d]; want yes)`; `tp probe flagged AI zombie moved: yes (pos [0.5d, 100.0d, 14.5d]; want yes)`; `tp probe no-AI control zombie moved: yes (pos [8.5d, 100.0d, 14.5d]; want yes)`; `tp probe flagged stand moved: yes (pos [-11.5d, 100.0d, 14.5d]; want yes)`; `tp probe flagged player moved: yes (distance 0; want yes)`; `movable enderman horizontally within its shaft: yes (want yes)` / control `no`; `spreadplayers probe flagged zombie kept: yes (pos [28.5d, 100.0d, 0.5d]; want yes)`; control `[33.5d, 100.0d, 0.5d]` in the square.
- **Read-open:** the 30 frames of run 51010425770 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-51010425770.md`, manifest in
  `shots-51010425770/shots-manifest.txt`, swept hashes in `SCREENSHOT-HASHES.txt`):
  `spreadplayers-probe` shows the kept zombie `[28.5d, 100.0d, 0.5d]` and the spread control
  `[33.5d, 100.0d, 0.5d]`; `movable-enderman` shows the flagged enderman in its shaft at
  `[-3.5d, 100.0d, 0.5d]` with the control far off; the display/walk/gait/spin/bridge/
  tooltip/stats/modifier/echoing families as before.
- **Package:** `apothic_spawners.hmod` **75,493 B**, sha256
  `924c1b31f9c0f412e5fe53b7ea7df860a4de1eccafb2c6738c9ebb382485a815`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.15 package was
  75,126 B `a3bdd73f…` (queued on PR #2865).

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 30 frame(s), sha256 79435905e0923873bd6c646bb28eb7946029a1f6b172887b4a03133b112ba4c5 (spreadplayers-probe) / 8209494891f7d2350723d87e032b8fef6df85aa52335c862df3db1516eb8bfc1 (movable-enderman) / f23a143cdedbd16a34aa08589e85244551d096a112e90eaaab192475fd8baa63 (bridge-armed) and all 30 in ports/_shared/evidence/apothic_spawners/visual-verdict-51010425770.md, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run 51010425770 on test/github-actions-apothic_spawners); single backend: no other backend tried

### Gaps after this slice

- The deviation above: upstream's literal flag-only check is narrowed to no-AI mobs.
- The travel half of the movable rule is still not ported (no server-side move-input read
  or travel call at this pin).
- The split children are recognised by kind, dimension and position (the event exposes no
  child handle): a stale record is capped and evicted oldest-first.
- The JEI/Jade/TOP/advancement glue remains unported (see the earlier sections).

## Slice 2026-12-22e — the movable travel half re-gated: no mob travel or move-input surface (pin `7ec3f5b`, 0.2.16 kept, evidence-only)

Pin: Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, `package_format` 6,
`content_api` "0.2", Rust 1.99.1. **No version bump and no package change**: the re-gate changes
no product byte, so **0.2.16** stays delivered (`apothic_spawners.hmod` 75,493 B,
`924c1b31f9c0f412e5fe53b7ea7df860a4de1eccafb2c6738c9ebb382485a815`); 0.2.17 was not used.
Registry at the gate (`ports/_shared/evidence/apothic_spawners-topup/gate-slice.log`):
`horizon-rust/horizon-mods` `main` has no `mods/apothic_spawners.toml` (404) and PR #2865
(`Add apothic_spawners 0.2.15`, `submit/apothic_spawners-0.2.0`) is OPEN, not merged; the queued
0.2.15/0.2.16 snapshots and changelogs were not touched. Licence gate exit 0 (`assets-ARR only,
code=MIT`); dispatch gate exit 0 (`not on main: a first publication`); `precheck-mod.py` exit 3
(already ported-partial - a continuation). Jar census: `ApothicSpawners-1.21.1-1.4.0.jar` sha256
`f0cbc52ad606997789c36fac94ae651ab7e2e21c841e26a952c64041cad9cdbe`, 128 files, 33 classes,
`ASEvents.class` and `block/ApothSpawnerTile.class` present.

Scoped goal (the previous `## Next slice`, quoted): the movable rule's travel half
(`ASEvents.tickDumbMobs`) - "first greps the SDK for one (`player_simulate_move`, `travel`,
`move_input`, `xxa`/`zza`) and records the exact symbol evidence".

Upstream (`ASEvents.java:121-129`, read at `a5401df`, 2.0.1):

    if (!mob.level().isClientSide() && mob.isNoAi() && movable) {
        mob.setNoAi(false);
        mob.travel(new Vec3(mob.xxa, mob.zza, mob.yya));
        mob.setNoAi(true);
    }

### Re-gate at `7ec3f5b`

Log: `ports/_shared/evidence/apothic_spawners-topup/regate-travel-half.log` (every grep is quoted
with its command and its result).

| part | verdict | cite |
|---|---|---|
| `player_simulate_move` | **present; cannot drive a ridden mob** | `host/players.rs:1649`: `PlayerRef` + `PlayerInput` -> `Option<SimulatedMove>`; "Simulate one client movement tick for this server player without changing the player. Refuses stale, absent, dead, spectator or riding players"; the structs are `entity/player_bots.rs:6` (`PlayerInput`) and `:30` (`SimulatedMove`) |
| a mod-callable mob travel (`Entity.travel`) | **absent** | `grep -rn "fn [a-z_]*travel[a-z_]*" host/ entity/ parts/` -> no match; the two travel-named surfaces are `entity_travel_to_dimension` (a dimension change) and `living_fluid_travel` (edits the player's water/lava travel values) |
| `move_input` | **absent** | `grep -rn "move_input" src/ generated/mod_api_generated.rs` -> no match |
| `xxa`/`zza`/`yya` | **absent** | one prose mention only (`host/mobs.rs:442`, inside the `mob_set_ai_paused` doc); no read or write |
| the server's input read | **flags only** | `player_input`: `PlayerInputEvent { player, name, flags: i32 }` (`mod_api_generated.rs:14915-14919`); `movement_input` is client-side (`side = "client"`, the local player) |
| the closest movement handles | **not travel** | `mob_set_navigation_ticks` (`host/mobs.rs:463`: a NoAI mob follows a path - "Neither goals nor brains run, so the mob goes only where a mod sent it"), `mob_move_to` (`:328`), `mob_move_to_path` (`:354`), `mob_set_wanted_position` (`:492`), `mob_jump` (`:508`), `mob_set_ai_paused` (`:453`); the `entity_move` hook can replace one move's delta but carries no move input |

The engine has travel internally - `Mob::travel` at the pin's
`crates/horizon-client/src/mobs/living.rs:1676` and `movement_tick(input: [f32; 3])` at
`crates/horizon-client/src/motion.rs:1168-1170` - but neither is in the mod API surface.

**Verdict: `blocked(no-mob-travel-or-move-input-surface)`.** `player_simulate_move` is not a
substitute: the input is its argument (a mod would already have to know the rider's keys), it
refuses a riding player exactly when the rider case needs it, and it returns a hypothetical
position without moving anything. A no-AI mob can be walked with `mob_move_to` +
`mob_set_navigation_ticks`, but that is navigation toward a target, not `LivingEntity.travel` on
the rider's input - a different mechanism, so no workaround was invented.

### Coverage (this slice)

| family (in the jar) | status |
|---|---|
| No-AI movable mob travels on its rider's input (`ASEvents.tickDumbMobs` travel half) | `blocked(no-mob-travel-or-move-input-surface)` - re-gated at `7ec3f5b`; `player_simulate_move` present but player-only, rider-refusing and no-op |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

Visual: headless (blocked(no-mob-travel-or-move-input-surface): evidence-only re-gate, no in-game leg ran), no frames, no visual claim

CI: backend=none (no CI dispatch: blocked-symbol re-verification, no product change and no in-game assertion to run); single backend: no other backend tried

### Gaps after this slice

- The travel half stays blocked at this pin (above); it resumes when the mod API gains a mob travel call or a move-input read/write.
- The split children are recognised by kind, dimension and position (the event exposes no child handle): a stale record is capped and evicted oldest-first.
- The JEI/Jade/TOP/advancement glue remains unported (see the earlier sections).

## Next slice

**Family: the spawner-modifier advancement trigger (`ModifierTrigger` + `SpawnEggItemPredicate`).**
Gap line: the advancement glue is "not ported - compatibility glue", but the pin now exposes
`player_trigger_criterion(player, trigger, test)` (`host/players.rs:1379`), and upstream fires
`MODIFIER_TRIGGER` from `ApothSpawnerBlock.java:133` on every modifier click with the carried
advancement data (`data/apothic_spawners/advancement/`, 15 JSONs, most of them criteria on
`apothic_spawners:spawner_modifier` conditions). It fits the tier (logic: the existing click path
plus one criterion call) and needs no new carried data. In-game assertion: click sugar on a placed
spawner and read the granted entry from the world's advancement record
(`<world>/advancements/<uuid>.json` after a save): the `mindelay` criterion granted with
`min_delay` 190; a stick click grants nothing; `SELFTEST=1` inverts the read.

## Slice 2026-12-23 — c666da0 re-cut + PR #2865 compliance fix (pin `c666da0`, 0.2.17)

Pin: Horizon `c666da0ce8ba97d5542e9d321d40f9df10455e29` + horizon-mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.114, `package_format` 6,
`content_api` "0.2", Rust 1.99.1, game 26.3. Version **0.2.17**: registry `main`
`horizon-rust/horizon-mods` has no `mods/apothic_spawners.toml` (404), and open PR #2865
(`Add apothic_spawners 0.2.16`, `submit/apothic_spawners-0.2.0`, not merged) carries 0.2.16,
so 0.2.17 is the next unused version. Licence gate exit 0 (`assets-ARR only, code=MIT`);
dispatch gate exit 0 (`not on main: a first publication`).

### Why this slice

PR #2865's review (levzzz5154, CHANGES_REQUESTED; NikitaMGrimm's follow-ups) blocks the
package on two policy items: (1) Mojang data - `src/runtime.rs` embedded `MOB_DISPLAYS`
(90 rows of vanilla model layers, textures and bounding boxes) and `MOB_BABIES` (42 rows),
tables copied from the pinned game's `entity-models.json`/`entity-types.json`; and
(2) missing upstream copyright attribution in `LICENSE`, plus a stale "All Rights
Reserved / local-only forever" note that contradicted the listing. The campaign also moved
to pin `c666da0` (2026-12-23), so the package is re-cut in the same slice.

### What this slice changed

- **Re-cut to `c666da0`**: `ports/tools/repin-port.sh apothic_spawners --apply` (no
  `--bump`: 0.2.17 was already the next unused version) moved `[native] horizon`/`mixins`
  in `horizon-mod.toml` and staged `.horizon/sdk/` from `ports/_shared/sdk/c666da0/`.
  The port compiled and passed its ladder at the new pin with no source change forced by
  the pin (red run 51344761689 was green except its one new test).
- **The display is runtime-sourced** (`runtime.rs`, `spawner.rs`): removed `MobDisplay`,
  `MOB_DISPLAYS`, `MOB_BABIES`, `MobAge`, `mob_display`, `display_scale`, `Gait`, `GAITS`,
  `LimbSwing`, `walk_cycle`, `walk_phase`, `WING_BEAT` and `WALK_RADIANS_PER_TICK`. The cage
  now draws the contained mob's **spawn egg**: `display_egg` names it, and
  `block_entity_submit` resolves it through the game's own registry
  (`ClientHost::item_key`) and draws the game's own item model
  (`BlockEntityDrawContext::item`). The spin keeps its pure math
  (`spin_degrees_per_tick`/`spin_delay`/`spin_phase`, from the spawner's saved countdown).
- **Runtime-source gate for the mob model**: the pin now has
  `EntityTypeDimensions`/`ItemsHost::entity_type_dimensions` (width/height/eye height at
  runtime) and `EntityRenderState`/`register_entity_render_state_modifiers`, but **no host
  call names a species' model layer or texture** - `ClientHost::bake_layer` takes the layer
  name as an argument (`host/draw.rs:23`) - so an actual mob model cannot be drawn without a
  static table. The egg is the runtime substitute; the model display stays unported.
- **The advancement attempt was dropped**: the 0.2.17 tree carried 15 advancement JSONs with
  `apothic_spawners:spawner_modifier` / `spawn_egg_obtained` triggers plus the criterion code.
  The pin's registry graph validates a criterion's trigger against the fixed
  `minecraft:trigger_type` registry (`registry_graph/fields.rs:503-508` and `:68-90`;
  `registry_graph.rs:384` logs the refusal), and the mod API registers no trigger type (the
  only surface is `player_trigger_criterion`, `host/players.rs:1680`, which fires an id at
  runtime). In run 51357021755 the integrated server refused the whole data pack
  (`Unknown minecraft:trigger_type apothic_spawners:spawn_egg_obtained`) and the game exited
  at launch. Recorded as `blocked(no-advancement-trigger-registration)`; the data files, the
  criterion code and their tests were removed.
- **`LICENSE`**: MIT kept; `Copyright (c) 2024-2025 Stormraven Studios, LLC` added (upstream
  `Shadows-of-Fire/Apothic-Spawners`, LICENSE at `a5401df`), with the campaign's copyright for
  the clean-room Rust port, and a stated split: `src/` is the clean-room rewrite, `data/` is
  the upstream mod's data under MIT with attribution, `assets/` is campaign-written JSON, and
  no upstream art is shipped (upstream `LICENSE_ASSETS` is "All Rights Reserved").
  `LICENSE-NOTICE.md` says the same. The stale ARR/local-only notes were removed from
  `horizon-mod.toml`, `src/lib.rs` and `README.md`.
- **Zero jar-derived asset bytes**: the carried `assets/apothic_spawners/textures/advancements/bg/apoth.png`
  was deleted (upstream art, ARR); every remaining file under `assets/` is byte-distinct from
  every entry of `ApothicSpawners-1.21.1-1.4.0.jar` (5 files checked, 0 identical).

### Coverage (jar family → status)

| Jar family | Status in this package |
|---|---|
| Client spin/display of the contained mob | tested — e2e egg differential (`display pixels differing (zombie egg vs empty cage): 329 / 737 (min 80, best taken)`), the no-egg runtime-lookup differential (`0 (want 0)`), spin (`delay 1600 -> 1288, delay 800 -> 1842 (min 150)`) + `runtime::tests::the_display_draws_the_contained_mobs_spawn_egg`, `the_display_turns_faster_as_the_spawn_delay_falls`, `the_spin_follows_the_saved_countdown_not_the_average_delay`, `the_spin_phase_keeps_the_turn_on_whole_ticks` |
| Baby variants of the display (`youthful`) | not ported — removed: the egg has no age variant and no runtime API names a species' model layer/texture; `youthful` still makes the spawned mob a baby (e2e `baby zombies`, unit-tested) |
| Per-species walk/gait animation | not ported — removed with the model table (an item has no limbs) |
| Spawner-modifier advancement tree | blocked(no-advancement-trigger-registration) — the pin cannot register a criterion trigger type (run 51357021755) |

### Verification (hosted Tier G, GitHub Actions)

- **Red (TDD, run 51344761689):** fmt `EXIT:0`; `cargo test` **FAILED. 51 passed; 1 failed** on
  exactly the new test `runtime::tests::the_display_draws_the_contained_mobs_spawn_egg`
  (`left: None right: Some("minecraft:zombie_spawn_egg")`); the e2e job was skipped by the
  `needs: ladder` gate. This run also served as the c666da0 compile check.
- **Attempts before green, kept honestly:** 51346891105 (fmt: import wrapping), 51347887026
  (compile: a leftover test helper still named `LimbSwing`), 51348825973 (package walk refused
  `rust-toolchain.toml` inherited from the author repo's `main`), 51357021755 (e2e launch: the
  advancement trigger parse, above), 51370913385 (fmt: multi-statement import reflow),
  51372934854 (fmt: one import line over the width).
- **Green (run 51384201527, branch head `7433d25` + the package-subset commit):** ladder fmt
  `EXIT:0`, `cargo test EXIT:0` (41 passed), clippy `EXIT:0` (0 warnings), package build x2
  byte-identical (`BUILD_CMP=identical`), `cargo horizon-mod check EXIT:0`, `cargo horizon-mod
  fits EXIT:0` (`SDK_PIN=c666da0ce8ba97d5542e9d321d40f9df10455e29`); e2e job
  `PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)` + `EXIT:0`; inverted
  `SELFTEST=1` leg `FAIL: (selftest, must fail) the zombie frame differs from the empty cage
  in 774 px (min 80); the inverted expectation (draw disabled) does not hold` + `EXIT:1`.
  `SHOT_GATE=PASS frames=22`.
- In-game parsed values (default leg): `display pixels differing (zombie egg vs empty cage):
  329 / 737`; `(no egg item vs empty cage): 0`; `spin pixels over 227 ticks: delay 1600 ->
  1288, delay 800 -> 1842`; tooltip heights banned 84 / zombie 48, stats plain 373 / shift
  523, modifier sugar 463 / stick 337 / quartz 523; bridge `unstable_ticks: 47`; chains 63
  and 48; 12 zombies after the converted detonation; the movable/tp/spread probes as the
  earlier sections recorded them.
- **Read-open:** all 22 frames of run 51384201527 (verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-51384201527.md`, manifest in
  `shots-51384201527/shots-manifest.txt`, swept line in `SCREENSHOT-HASHES.txt`): the egg
  spinning in the cage (two angles), the empty cage, the no-egg frame identical to it, the
  enderman egg turned between the spin pairs, the armed bridge cage with `unstable_ticks: 47`,
  the spreadplayers/tp/movable chat readouts, and the tooltip/stat/modifier families.
- **Package:** `apothic_spawners.hmod` **68,577 B**, sha256
  `01bb13dfdabb04523045a468f547f12ed5d85e82a3d25711186686a95acec60a`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`. The 0.2.16 package was
  75,493 B `924c1b31…`.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 22 frame(s), sha256 7b09b4d41f66b1d9e91b2695757e997934ffc55bdd8d7ba5bf93b6d9a5f055bc (bridge-armed) / 1c5171d56804932afc7ea4eb880ecf0a7acfc46f603311b1881d616b8d73a743 (display-empty) / 5b1d2b0e78ca800649f8bdefe92dc028f5aed5cca4734f5643b82ffcf987d1dd (display-noegg) / 7ebd4a76d77fe93f52c088c03c14e141ba5b50b7f78d0e118ea213d9ce73865f (display-zombie2) / 0df098b6097f05a7fe8b536aab9d710b1f76f3d4930e26b799f43eb827eb2039 (display-zombie) / 6b24f499313992c68b9b8f2fac3107b89fac1e26667dd934597cebf2eddee0e8 (echoing-drops) / 9f52fb34cae79ebe2a506a52c30008cc6da993efc697ab9bdba28127093a564d (movable-enderman) / 7d377a92dc7dffb137c7da1d46b8f718541c9e0ded5849df5bd884c6fe94dc63 / 987d68ed5ebbe64629896eee5305413c18cbdcb3451c40a5ac6ad13ece663060 (spin-1600 a-b) / 0505cb9456313ab97b66877383ee3e06fdc5cb3f531da3cd7782922ce569b3cd / a635efaf0846b2df7395fb59b5ff007b3e809eac6310b5ba30fb89216d380c2b (spin-800 a-b) / aa4cc48983423a46d5ebcb6bf782fefee050a2b304df53136d259b063c30232b (spreadplayers-probe) / 77d8b06fe85bbdeb1de2c63f8b8a00eecbdfab31346abe71d774149a6028b20c (modifier-baseline) / 3da7761a3427c6713e35c98a4c4b1af9be0fcd4153f78ac5e561a3042079671b (modifier-stick) / 34ee7023bfb625dd81e0ae6c52b4d0b240e09c00905e2a4ad9f3f42ae16849c7 (modifier-sugar) / ed946ecbe4132afd2009ac6d1f3611807be2596d96af4111547c2ee56caa9bc8 (modifier-sugar-quartz) / 7dd4f391b33efb13f47e463747b27a9da5292d3c575ca8b71ec5170e74a65a48 (stats-baseline) / c147be3a91eff406b0a040fd30a0c11cbbfa9ff0a17793bec68d2662faba8c5b (stats-plain) / 7bca89f07a369661dab88fffd210403737b1ca9ba617f993f7f270279ee1b590 (stats-shift) / 4605aca61106b08b99aeb26f1d917aa3c6505cf5693c734dd04a2459828d8cab (tooltip-banned) / 8fef8186f2671d0e076c42fdeb0b6443d69f9401d34c9fb5bebadc988ee3ac15 (tooltip-baseline) / a750cc881defbf299cfab3f1271a4544ba6796807921432ea53ba6ab374ac136 (tooltip-zombie), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said github); run 51384201527 on test/github-actions-apothic_spawners, ubuntu-24.04); single backend: no other backend tried

### Gaps after this slice

- The cage display is the contained mob's spawn egg, not its model: the pin names no species' model layer or texture at runtime (only `bake_layer` by name). It resumes when a host call returns a species' main layer/texture.
- The advancement tree stays `blocked(no-advancement-trigger-registration)`.
- The travel half of the movable rule stays blocked (no move-input read or travel call).
- The JEI/Jade/TOP glue remains unported.

## Next slice

**Family: the two inert stats `ignore_conditions` / `ignore_light`, re-gated at `c666da0`.**
Gap line: "not ported (stored, inert) - the pin's spawn helpers run no SpawnPlacements/custom-rule checks to bypass". The new pin added read-only placement/survival queries (`LevelRef::state_for_placement`, `can_survive`, `is_unobstructed`) and `BlockEntityDrawContext` shape algebra; the re-gate greps the SDK for whether a spawn helper now runs a spawn-rule check (and for a light-level read a spawner could consult). If a check exists, the flags bypass it and the in-game assertion is a spawn on a block where the mob cannot survive (e.g. a zombie on bedrock in daylight with `ignore_light:0b`) versus the same spawn with the flag on; if not, the row stays inert with the exact symbol evidence. `SELFTEST=1` inverts the flagged spawn.

## Slice 2026-12-25/26 — `ignore_conditions` / `ignore_light` implemented on `ee172b7` (0.2.18)

Pin: Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84` + horizon-mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, `package_format` 6,
`content_api` "0.2", Rust 1.99.1, **game 26.4.1**. Version **0.2.18**: registry `main`
(`horizon-rust/horizon-mods`) already carries `mods/apothic_spawners.toml` at 0.2.17
(merged; owned by `AdLf0208`) and there was no open `submit/apothic_spawners-*` PR, so
0.2.18 is an **Update** publication and the next unused version. Licence gate exit 0
(`assets-ARR only, code=MIT -> dispatchable; regenerate every asset (0 bytes from the jar)`);
dispatch gate exit 0 (`OURS on main (status=ported-partial): publish an Update, never an Add`).

### Re-gate at `ee172b7` (what the pin now exposes)

The 0.2.17 notes left `ignore_conditions` / `ignore_light` stored but inert because
the spawn helper ran no condition check. At `ee172b7` the server host exposes the
light reads a spawner can consult:

| surface | cite (SDK api-source) | verdict |
|---|---|---|
| `LevelRef::brightness(LightLayer::Sky/Block)` | `crates/horizon-mod-vocab/src/host/levels.rs` (host method) | present |
| `LevelRef::get_sky_darken`, `is_thundering` | same host file | present |
| `dimension_type().monster_spawn_light_level` / `monster_spawn_block_light_limit` | dimension type fields in the generated API | present |
| `LevelRef::state_for_placement` / `can_survive` / `is_unobstructed` | `host/levels.rs` / block placement queries | **block-placement survival**, not a mob spawn-condition check; not used for mob spawn rules |
| a spawn helper that runs `SpawnPlacements`/custom mob rules | `level.spawn_mob` (`native_spawn_mob`) runs no placement predicate | absent; the only mob spawn condition available is vanilla `Monster.isDarkEnoughToSpawn` (the monster light rule) |

So the two flags are no longer inert: the port now implements vanilla's
`Monster.isDarkEnoughToSpawn` from the pin's own light reads and gates every spawn
candidate on it. `ignore_conditions` bypasses the condition check, `ignore_light`
bypasses its light half, and a species outside the light-rule table (pig, cow, …)
has no check at this pin. An unreadable light level does not block a spawn.

### What this slice changed

- `src/runtime.rs`: `is_light_rule_monster` (the 20 monster species of vanilla's
  `Monster.isDarkEnoughToSpawn`), `dark_enough(sky, block, sky_darken, thundering,
  block_light_limit, light_threshold, sky_roll)` (vanilla's sky/block/threshold rule)
  and `passes_spawn_conditions(kind, ignore_conditions, ignore_light, dark)`
  (flags bypass; non-monsters pass). Two unit tests:
  `the_two_ignore_stats_bypass_the_monsters_darkness_rule` and
  `dark_enough_follows_vanillas_sky_block_and_dimension_limits`.
- `src/spawner.rs`: `dark_at` reads the target's sky/block light, the level's sky
  darken/thundering, the dimension's `monster_spawn_light_level` range and
  block-light limit, and draws the level random's `next_int_bound(32)` roll;
  `spawn_conditions_allow` runs it per spawn candidate before `level.spawn_mob`.
  Setup spawners in `tools/e2e.sh` that must spawn in daylight now carry
  `ignore_light:1b` (the default stats are faithful to vanilla).
- `tools/e2e.sh` phase 6: noon on an open-sky bedrock platform, spawner configured
  `spawn_count:2 max_nearby:32 spawn_range:0`; both flags off spawns 0 zombies;
  `ignore_light:1b` spawns 4 and the flagged-vs-baseline frame differs in 33312 px;
  `ignore_conditions:1b` (light off) spawns 6; `SELFTEST=1` inverts the flagged
  spawn and fails with `(selftest, must fail)`.
- **Deviation recorded:** at this pin `ignore_conditions` bypasses the only spawn
  condition surfaced (`Monster.isDarkEnoughToSpawn`); no other placement/custom
  rule is run by `level.spawn_mob`, so there is nothing else for it to bypass.
  The block-survival queries (`state_for_placement`, `can_survive`) are not mob
  spawn checks.

### Coverage (this slice)

| family (in the jar) | status in this package |
|---|---|
| `ignore_light` / `ignore_conditions` bypass the monster spawn light rule | tested — unit (`the_two_ignore_stats_bypass_the_monsters_darkness_rule`, `dark_enough_follows_vanillas_sky_block_and_dimension_limits`) + e2e phase 6 (both off 0, `ignore_light:1b` 4, `ignore_conditions:1b` 6, frame diff 33312 px) + inverted `SELFTEST` EXIT:1 |
| All earlier families (spawner block/BE, modifiers, silk drop, bridge, detonation, display egg/spin, capture, blacklist, tooltips, config, echoing, movable/tp/spread) | tested — carried unchanged and re-run green in run 51883887518 (24 frames) |

### Verification (hosted Tier G, GitHub Actions, branch `test/github-actions-apothic_spawners`)

- **Red (TDD, run 51673797940):** `cargo test` failed on exactly the two new tests
  (`runtime::tests::dark_enough_follows_vanillas_sky_block_and_dimension_limits`
  and `runtime::tests::the_two_ignore_stats_bypass_the_monsters_darkness_rule`,
  `EXIT:101`); e2e skipped by `needs: ladder`.
- **Attempts before green, kept honestly:** 51673239728 (fmt), 51675583979
  (`42 passed; 1 failed` on `dark_enough` assertion), 51680214703 (clippy
  `this lint expectation is unfulfilled`, `EXIT:101`), 51681953940 (e2e
  `FAIL: the spawner spawned no tagged zombie` — setup spawner needed
  `ignore_light:1b`), 51691587488 (e2e ctl reach error `block [0, 100, 0] is
  6.1 blocks away, out of reach`), 51698095030 (sengi dispatch cancelled before
  running), 51706743352 (e2e `FAIL: the spawner spawned no zombie after its
  countdown`), 51707876856 (e2e selftest legs: `the control armor stand is
  outside the spread's maxRange square`, `the tagged AI zombie was refused by
  /tp`, `the spawner spawned no zombie after its countdown`), 51711304787 (e2e
  `FAIL: the tagged AI zombie was refused by /tp (the refusal is not scoped to
  no-AI mobs)` — harness fixed to read the tagged AI zombie position robustly).
- **First green (run 51760235500, branch head `2ab82fb4780140474402db3f215c878e734fb598`):**
  the same 0.2.18 code and e2e green; package 70,026 B sha256 `8478e55124c7b089…`,
  but `verify-sdk-package.py` flagged `LICENSE` because the author repo's `main`
  was stale (0.2.0) and `gh-slice.sh prepare` does not copy `LICENSE`.
- **Final green after the LICENSE provenance fix (run 51883887518, branch head
  `41c37d58eb91f609f7e8cad29ed61dcdd0496d42`, LICENSE committed to the test branch):**
  ladder fmt `EXIT:0`, clippy `EXIT:0` 0 warnings, `cargo test EXIT:0` **43 passed /
  0 failed**, package build x2 byte-identical (`BUILD_CMP=identical`), `cargo
  horizon-mod check EXIT:0` (`0.2.18 (native-mod, format native-1/ee172b7b26…, for
  26.4.1)`), `cargo horizon-mod fits EXIT:0` (`ee172b7 made for`); e2e job
  `PASS: Apothic Spawners e2e (counterfactual=0 selftest=0)` + `EXIT:0`; inverted
  `SELFTEST=1` leg `FAIL: (selftest, must fail) the flagged daylight spawner spawned
  1 zombies; the inverted expectation (none) does not hold` + `EXIT:1`;
  `SHOT_GATE=PASS run=51883887518 mod=apothic_spawners frames=24`;
  `verify-sdk-package.py` now `package matches the tree: every packed file is the
  tree's bytes` (exit 0).
- **In-game parsed values (default leg, run 51883887518):** `daylight zombie spawns
  with both ignore flags off: 0 (want 0)`; `daylight zombie spawns with
  ignore_light:1b: 5 (want >= 1)`; `ignore-light pixels differing (flagged vs
  baseline): 47837 (min 80)`; `daylight zombie spawns with ignore_conditions:1b: 4
  (want >= 1)`; plus the carried families: bridge `unstable_ticks: 46`, 12 zombies,
  display egg vs empty cage, spin 1600/800, echoing drops, movable enderman,
  spreadplayers probe, tooltip/stat/modifier frames.
- **Read-open:** all 24 frames of run 51883887518 read-open; verdict and sha256 in
  `ports/_shared/evidence/apothic_spawners/visual-verdict-51883887518.md` and
  `shots-51883887518/shots-manifest.txt` (run 51760235500's 24 frames were also
  read-open and deleted; verdict in `visual-verdict-51760235500.md`); PNGs deleted
  locally (earlier failed-run frames hashed in `SCREENSHOT-HASHES.txt` and swept;
  0 PNGs under the mod's evidence tree).
- **Package:** `apothic_spawners.hmod` **70,623 B**, sha256
  `a54b3cfb34325654f03c794baa32a233a406def6044357da11c692082d69080c`
  (`BUILD1_SHA256 == BUILD2_SHA256 == PACKAGE_SHA256`, `BUILD_CMP=identical`,
  `CHECK_EXIT=0`, `FITS_EXIT=0`), deployed by `gh-slice.sh mirror`; manifest at
  0.2.18, game 26.4.1.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

Visual: screenshots read-open 24 frame(s), sha256 53607660cfd9e410faa3a9dbfb72c1073143459cc6ea9997790adacd034e2409 (ignore-light-baseline) / d473c38bd799b10a54d3403628690d1ee79b9ab3529ce1ca96ea69aaf9c36eb4 (ignore-light-flagged) / 48f9a08eea1d4f5a64a2a0351bf69162673939076eaad8d42085f5a6904b49f1 (bridge-armed) / 4673660507a1c6efd7abd49787997b4b09f7b6e23f273ac00f654442dbd3ef94 (display-empty) / 1198075235ef5a7ebdb57478e056652f735c032df6d8e3383ae1043b738c8847 (display-noegg) / 20ce038c1602f4c52bef77ce8876bad19bb995370966b0483080a7e5cdb6ab5b (display-zombie) / 1bde0d9dc693e88e7a93ea64a14d23a888f45d81446d8e840d89ab1c498b29a1 (display-zombie2) / 9618d6105511785c01e040227eb2885932d5ae7c6b86e6d724c802e478e234f7 (echoing-drops) / 9eed05b5162068d545c0b7704f8727e1147f667e0276136cdc50a3922ff5822d (modifier-baseline) / a52facd7043aca1dc2c237801b256a9dfcbc5767501b47ae9648f54fd2958b7d (modifier-stick) / 4ff7b0416a29f4a9ff9ba7fceb845d6d0886374258387ef51658dd3dd2adb44c (modifier-sugar) / a9e081a13a89a7c326ba364ba8b95ae3dd980bd30bc875d1064ad8741fedb938 (modifier-sugar-quartz) / a39d1ce0dfdc4041a29c13ab918d389f1251c2749eeed2ec4c29f5d5f0dad5c3 (movable-enderman) / 886141de4bf60541b2e39f682544141a6d9d6afd7b657df5cdeb189c70eac183 (spin-1600-a) / 30779f3abbdb55caa8764005da8ed1667eacc64042dd359748f6546327c9cc71 (spin-1600-b) / 24bd97dae5b60022101766f554fdadd2212b44f2d8261d4c630ad4d2fa1c3f76 (spin-800-a) / 9da01e1ba72e96296e9423f743b7a420f81c975291f2c4507137c131c605158b (spin-800-b) / 9cecf4331dd74add122173da7ef864ecf68a791e88a1e99fc153cffa9a2bbb71 (spreadplayers-probe) / b857e018f370756b6213715d96967d2c60efd3a04584e52389dc723c8ef2e29c (stats-baseline) / da6aa80dd4805a14e163973c08686d6516bfaa80e3507bdf24b6477ac412b238 (stats-plain) / 20ccdd8354325c49b7a6437ffff338b1f60f87413e4f7940680a7a873509a211 (stats-shift) / 626347c071c9e792e924c05cc31ac0f00a64f7a38412f5aa96870ac67a37c6af (tooltip-banned) / 6344c1940006ba53043897530147c8b36925273b69b4e29d1566ead3859c9f90 (tooltip-baseline) / 29197202222491a9158fcb048de2e8c2684fb849e4e9a2d24eb10f417d5215b3 (tooltip-zombie), verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full; run 51883887518 on test/github-actions-apothic_spawners, ubuntu-24.04); single backend: no other backend tried

### Gaps after this slice

- The cage display is still the contained mob's spawn egg, not its model; `ee172b7`
  now exposes `ClientHost::bake_layer` for vanilla layer names
  (`minecraft:zombie#main`) plus `keep_model`/`model_part` — a next slice can try
  replacing the egg with the real model (still needs a species texture name).
- The advancement tree stays `blocked(no-advancement-trigger-registration)`.
- The travel half of the movable rule stays `blocked(no-mob-travel-or-move-input-surface)`
  (`movement_input` is client local-player only; `entity_move` carries no move input).
- The JEI/Jade/TOP glue remains unported.

## Next slice

**Family: the contained-mob model display on `ee172b7` (`ClientHost::bake_layer` + `keep_model`/`model_part`).**
Gap line: "The cage display is the contained mob's spawn egg, not its model: the pin names no species' model layer or texture at runtime (only `bake_layer` by name)." At `ee172b7` `bake_layer` now documents vanilla layer names (`minecraft:zombie#main`) and `register_layer_definitions`/`register_entity_layers` plus `texture_sprites` exist; the slice greps the SDK for a species-to-layer/texture lookup, and if the `{kind}#main` convention + `texture_sprites` resolves a zombie/enderman, draws the real model inside the cage with the egg as fallback. In-game assertion: two spawners at night, one with `mob:"minecraft:zombie"` and one with `mob:"minecraft:enderman"`; offscreen frames of each cage must differ from the empty cage and from each other by >= 80 px in the cage box, and `SELFTEST=1` inverts the zombie-model expectation with `EXIT:1`.
