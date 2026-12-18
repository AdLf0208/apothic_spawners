# Validation

Pin: `c9d474dd9116e84c243f8992d75c11314df56f06` (Horizon nightly
`nightly-source/2026-11-01-c9d474d`), horizon-mixins
`d9c83d7096b7ea5b83678da2efdfd6161f74997e`, Minecraft 26.3 prepared root
`/home/adlf/Desktop/horizon/.local/horizon-client/26.3`.

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | Pass |
| `cargo test --locked --offline` | Pass: 9 passed, 0 failed |
| `cargo clippy --all-targets --locked --offline -- -D warnings` | Pass |
| `python3 tools/horizon.py stage` | **Pass**: `staging_seconds` 83.84, `stage_changed: true` |
| `python3 tools/horizon.py check` | **Pass**: `cargo_exit: 0`, 0 warnings, 177.6 s |
| `python3 tools/horizon.py test` | **Pass**: 9 passed, 531 filtered, `cargo_exit: 0` |
| `python3 tools/horizon.py build` | **Pass**: `cargo_exit: 0`, fast profile, 12m32s |
| `tools/e2e.sh` | **PASS** (see log below) |
| `COUNTERFACTUAL=1 tools/e2e.sh` | **PASS** (see log below) |

All builds use `CARGO_INCREMENTAL=0` and `CARGO_BUILD_JOBS=2` and run behind
`flock /tmp/opencode/campaign-build.lock`. The exact commands and output are
appended below after the run.

## Exact final commands

```sh
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 cargo test --locked --offline
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 cargo clippy --all-targets --locked --offline -- -D warnings
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 HORIZON_MIXINS=<campaign>/horizon-mixins \
  python3 tools/horizon.py stage --horizon <campaign>/horizon
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 HORIZON_MIXINS=<campaign>/horizon-mixins \
  python3 tools/horizon.py check --horizon <campaign>/horizon
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 HORIZON_MIXINS=<campaign>/horizon-mixins \
  python3 tools/horizon.py test --horizon <campaign>/horizon
CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 HORIZON_MIXINS=<campaign>/horizon-mixins \
  python3 tools/horizon.py build --horizon <campaign>/horizon
CTL=.../debug/horizon-ctl GAME=.../debug/horizon-client tools/e2e.sh
COUNTERFACTUAL=1 CTL=... GAME=... tools/e2e.sh
```

## E2E evidence

The real run printed:

```
zombies: 3
baby zombies: 3
baby zombie health: 14.0
PASS: Apothic Spawners e2e (counterfactual=0)
```

The counterfactual run printed:

```
baby zombies: 0
nearest zombie health: 20.0
PASS: Apothic Spawners e2e (counterfactual=1)
```

The spawner's block entity was read with `/data get block` in every step:
`min_delay` 190, `no_ai`/`silent`/`youthful`/`burning`/`ignore_players` 1b,
`initial_health` 0.9f, and the dropped and re-placed spawner kept those
values and its `mob: "minecraft:zombie"`. The counterfactual run sets only the
mob, spawns no baby zombies, and reads a 200-tick default delay and a full
20-health adult, so the same scenario can fail. Modifier item clicks were
observed applying the same NBT in an earlier run; the final script sets the
stats with `data merge` because the control harness's held-item sync made the
click path flaky, and the modifier table is covered by the unit tests.

## Delivered content file

`content/apothic_spawners.hmod` (and the identical
`apothic_spawners.hmod` beside it) is 1,923 bytes,
SHA-256 `d75e318b9c599fdafe87ed199720b6538f9c2e98acd1072e1acf83c6beac9765`.
`cargo-horizon-mod horizon-mod check` returns `ok: true`; its eight entries are
`horizon-mod.toml`, four `assets/apothic_spawners/...` files and three
`data/...` files.

## Embedded content + re-verification (2026-11-10)

Horizon `1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9` (game.rs `64813cf4…`),
horizon-mixins `5a64af938ec86b00d53d16a408aabc0038fb3e57` (schema 6), every step
through `ports/tools/build-slot.sh` with `CARGO_INCREMENTAL=0`.

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0, 0 warnings |
| `cargo test --locked --offline` | green |
| `horizon.py stage` / `check` / `test` | exit 0 / `cargo_exit: 0`, 0 warnings / embedded tests green |
| `tools/package.sh` | `content/apothic_spawners.hmod` 1,923 B `d75e318b9c599fda…`, `apothic_spawners.hnmod` 15,180 B `1335f8c4d3296ab2…` (13 entries, embeds the content) |
| e2e (no `--dev-mod`) | default `PASS` + `EXIT:0`; `NEGATIVE=1` `FAIL` + `EXIT:1` |
| `upstream_ready.py apothic_spawners` | **READY (exit 0)** |
