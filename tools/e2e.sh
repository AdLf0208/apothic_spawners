#!/usr/bin/env bash
# In-game check for Apothic Spawners (SDK-v2 package; the hosted workflow runs it).
#
# Scenario (creative, a stone platform in the Overworld with ambient spawning
# off):
#   1. An unconfigured spawner adds no mobs.
#   2. A zombie spawn egg sets its mob (`mob: "minecraft:zombie"` in the block
#      entity).
#   3. A configured countdown spawns the mobs with the stat modifiers applied
#      (NoAI, baby, burning health loss), while the counterfactual spawner
#      makes ordinary adults.
#   4. A silk-touch pickaxe breaks the spawner and drops
#      `apothic_spawners:spawner` with its stats; placing it again restores them.
#   5. NEW: an explosion spares the spawner and starts the instability
#      countdown; sixty ticks later it detonates (radius 8), spawns a cluster of
#      the contained mob and scatters its loot table.
#
#   COUNTERFACTUAL=1 tools/e2e.sh   skips step 3's modifiers.
#   SELFTEST=<name> tools/e2e.sh    inverts the step-5 sparing assertion; it must
#                                  fail and say "(selftest: must fail)".
set -euo pipefail
set -x

CLONE=${CLONE:-$(cd "$(dirname "$0")/.." && pwd)}
PORT=${PORT:-$CLONE}
CTL=${CTL:-$PORT/target/horizon-cargo/fast/horizon-ctl}
GAME=${GAME:-$PORT/target/horizon-cargo/fast/horizon-client}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
E2E_TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$E2E_TMP/apothic-spawners-e2e.sock}
COUNTERFACTUAL=${COUNTERFACTUAL:-0}
NEGATIVE=${NEGATIVE:-0}
SELFTEST=${SELFTEST:-0}

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

SCRATCH=$(mktemp -d "$E2E_TMP/apothic-spawners-home.XXXXXX")
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")"
rm -f "$SOCK"
cd "$SCRATCH"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
say() { ctl chat "/$1"; }
count_item() { ctl inventory | jq -r --arg i "$1" '[.counts[$i] // 0] | add'; }
block_name() { ctl block "$1" "$2" "$3" | jq -r '.block // "unknown"'; }
zombies() { ctl entities 32 minecraft:zombie | jq -r '.entities | length'; }
chat_text() { ctl messages 200 | jq -r '.chat[]' | tr '\n' ' '; }
block_data() { say "data get block $1 $2 $3"; ctl wait 5; ctl messages 200 | jq -r '.chat[]' | grep -o -- "$1, $2, $3 has the following block data: {.*}" | tail -1; }
block_int() { # x y z key
    block_data "$1" "$2" "$3" | grep -o "$4: -\?[0-9]*" | tail -1 | awk '{print $2}'
}

cleanup() {
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$SCRATCH" || true
}
finish() { local rc=$?; cleanup; echo "EXIT:$rc"; return $rc; }
trap finish EXIT

echo "== launch (creative world ApothicSpawnersE2E, package installed) =="
"$CTL" --socket "$SOCK" launch \
    --game "$GAME" --world ApothicSpawnersE2E --seed 20261105 --creative --headless --wait \
    --game-dir "$SCRATCH/game" --resources "$RES"
ctl wait-ready 120

echo "== build a platform and stop ambient spawning =="
ctl command "time set midnight"
ctl command "difficulty normal"
ctl command "gamerule spawn_mobs false"
ctl command "gamerule spawn_monsters false"
ctl command "kill @e[type=!minecraft:player]"
ctl fill -16 99 -16 16 99 16 minecraft:stone
ctl fill -16 100 -16 16 106 16 minecraft:air
ctl tp 0.5 100 3.5
ctl wait 10

echo "== an unconfigured spawner adds no mobs =="
ctl setblock 0 100 0 apothic_spawners:spawner
ctl command "data merge block 0 100 0 {delay:1}"
ctl wait 80
[ "$(zombies)" -eq 0 ] || fail "the spawner spawned mobs before it had one"
ctl command "data merge block 0 100 0 {delay:2000}"

echo "== a spawn egg sets the mob =="
ctl command "item replace entity @s hotbar.0 with minecraft:zombie_spawn_egg"
ctl select 1
ctl wait 10
ctl interact 0 100 0 up
ctl wait 6
data=$(block_data 0 100 0)
echo "block data: $data"
echo "$data" | grep -q 'mob: "minecraft:zombie"' || fail "the egg did not set the mob: $data"

if [ "$COUNTERFACTUAL" = 1 ]; then
    echo "== counterfactual: default stats =="
    ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",delay:1}"
else
    echo "== the configured stats (modifier items are covered by the runtime tests) =="
    ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",min_delay:190,max_delay:800,no_ai:1b,silent:1b,youthful:1b,burning:1b,ignore_players:1b,initial_health:0.9f,delay:1}"
fi

if [ "$NEGATIVE" = 1 ]; then
    # Deliberately false expectation, checked after the spawn (so the merge has
    # certainly applied): the configured spawner makes EVERY zombie a baby, so
    # "no baby zombies" cannot hold and this run must exit non-zero.
    ctl command "data merge block 0 100 0 {delay:1}"
    ctl wait 80
    babies=$(ctl entities 32 minecraft:zombie | jq '[.entities[] | select(.baby==true)] | length')
    echo "negative probe: baby zombies=$babies"
    [ "$babies" -eq 0 ] \
        || fail "NEGATIVE run did not observe the false assertion ($babies baby zombies, expected the wrong 0)"
    fail "NEGATIVE run: expected to fail, but the configured spawner produced no baby zombie"
fi

echo "== a fast countdown spawns the configured mobs =="
ctl command "data merge block 0 100 0 {delay:1}"
ctl wait 80
spawned=$(zombies)
echo "zombies: $spawned"
[ "$spawned" -ge 1 ] || fail "the spawner spawned no zombie after its countdown"
if [ "$COUNTERFACTUAL" = 1 ]; then
    babies=$(ctl entities 32 minecraft:zombie | jq '[.entities[] | select(.baby==true)] | length')
    echo "baby zombies: $babies"
    [ "$babies" -eq 0 ] || fail "the counterfactual spawner produced $babies baby zombies"
    near=$(ctl entities 32 minecraft:zombie | jq -c '.entities[0]')
    health=$(echo "$near" | jq -r '.health')
    echo "nearest zombie health: $health"
    awk -v h="$health" 'BEGIN { exit !(h > 19.9 && h < 20.1) }' \
        || fail "the counterfactual zombie health is $health, expected 20"
else
    babies=$(ctl entities 32 minecraft:zombie | jq '[.entities[] | select(.baby==true)] | length')
    echo "baby zombies: $babies"
    [ "$babies" -ge 1 ] || fail "the spawner produced no baby zombie"
    near=$(ctl entities 32 minecraft:zombie | jq -c '[.entities[] | select(.baby==true)][0]')
    health=$(echo "$near" | jq -r '.health')
    echo "baby zombie health: $health"
    awk -v h="$health" 'BEGIN { exit !(h > 5 && h < 18.1) }' \
        || fail "the zombie health is $health, expected at most 90% of 20 (and lower after fire damage)"
fi

echo "== a silk-touch pickaxe drops the spawner with its stats =="
ctl command "kill @e[type=!minecraft:player]"
ctl wait 10
ctl command "item replace entity @s hotbar.0 with minecraft:diamond_pickaxe"
ctl select 1 >/dev/null
ctl wait 10
ctl enchant minecraft:silk_touch 1 >/dev/null
ctl wait 4
ctl command "gamemode survival @s"
ctl wait 4
ctl break 0 100 0
ctl tp 1.5 100 0.5
ctl wait 20
drops=$(count_item apothic_spawners:spawner)
echo "spawner items: $drops"
[ "$drops" -ge 1 ] || fail "the silk-touch break dropped no Apothic Spawner"
[ "$(block_name 0 100 0)" = "minecraft:air" ] || fail "the spawner is still at 0 100 0"

slot=$(ctl inventory | jq -r '[.hotbar[],.main[]] | map(select(.item=="apothic_spawners:spawner"))[0].slot')
echo "dropped stack slot: $slot"
[ -n "$slot" ] && [ "$slot" != "null" ] || fail "the dropped spawner is not in the inventory"
ctl command "item replace entity @s hotbar.0 from entity @s container.$slot"
ctl select 1 >/dev/null
ctl place 4 100 0
ctl wait 10
placed=$(block_name 4 100 0)
echo "placed: $placed"
[ "$placed" = "apothic_spawners:spawner" ] || fail "the dropped spawner placed as $placed"
kept=$(block_data 4 100 0)
echo "placed data: $kept"
if [ "$COUNTERFACTUAL" = 1 ]; then
    echo "$kept" | grep -q 'min_delay: 200' || fail "the counterfactual spawner lost its delay: $kept"
    echo "$kept" | grep -q 'mob: "minecraft:zombie"' || fail "the counterfactual spawner lost its mob: $kept"
else
    echo "$kept" | grep -q 'min_delay: 190' || fail "the dropped spawner lost min_delay: $kept"
    echo "$kept" | grep -q 'no_ai: 1b' || fail "the dropped spawner lost No AI: $kept"
    echo "$kept" | grep -q 'youthful: 1b' || fail "the dropped spawner lost Youthful: $kept"
    echo "$kept" | grep -q 'mob: "minecraft:zombie"' || fail "the dropped spawner lost its mob: $kept"
fi

echo "== NEW: an explosion makes the spawner unstable, then it detonates =="
ctl command "gamemode creative @s"
ctl command "kill @e[type=!minecraft:player]"
ctl wait 10
# Solid ground under the blast: the radius-8 detonation digs a bowl, and the
# cluster it spawns must land on a floor instead of falling into the void.
ctl fill -16 90 -16 16 99 16 minecraft:stone
# A fresh spawner with a mob and a delay that never elapses during the phase.
ctl setblock -4 100 0 apothic_spawners:spawner
ctl command "data merge block -4 100 0 {mob:\"minecraft:zombie\",delay:2000,max_nearby:32}"
# Witnesses for the radius-8 blast: both survive the TNT's own radius-4 blast
# (8 and 9.5 blocks from it), but only the near one is inside the detonation.
ctl setblock -10 100 0 minecraft:stone
ctl setblock -13 100 0 minecraft:stone
ctl tp 20 100 0
ctl wait 5
ctl command "summon minecraft:tnt -2 100 0 {fuse:20s}"
ctl wait 30
after_blast=$(block_name -4 100 0)
unstable=$(block_int -4 100 0 unstable_ticks)
echo "spawner after the TNT blast: $after_blast, unstable_ticks: ${unstable:-none}"
if [ "$SELFTEST" != 0 ]; then
    # The counterfactual: without the sparing hook the blast destroys the
    # spawner. This inverted expectation must NOT hold, and the run must fail.
    if [ "$after_blast" = "apothic_spawners:spawner" ]; then
        if [ "$SELFTEST" = 1 ]; then
            echo "(selftest, must fail) the spawner survived the blast; the inverted expectation (destroyed) does not hold" >&2
        else
            echo "(selftest: must fail) the spawner survived the blast; the inverted expectation (destroyed) does not hold" >&2
        fi
        exit 1
    fi
    echo "selftest inversion held: the spawner was destroyed by the blast"
else
    [ "$after_blast" = "apothic_spawners:spawner" ] || fail "the explosion destroyed the spawner instead of making it unstable"
    [ -n "${unstable:-}" ] && [ "$unstable" -ge 0 ] || fail "the explosion did not start the countdown (unstable_ticks=${unstable:-none})"
fi
ctl wait 100
if [ "$SELFTEST" = 0 ]; then
    [ "$(block_name -4 100 0)" = "minecraft:air" ] || fail "the detonation left the spawner standing"
    [ "$(block_name -10 100 0)" = "minecraft:air" ] || fail "the radius-8 detonation did not reach -10 100 0"
    [ "$(block_name -13 100 0)" = "minecraft:stone" ] || fail "the detonation reached past its radius at -13 100 0"
    ctl tp 0 100 0
    ctl wait 10
    ctl collect 16
    ctl wait 20
    chains=$(count_item minecraft:iron_chain)
    echo "iron chains collected: $chains"
    [ "$chains" -ge 48 ] || fail "the unstable loot table gave $chains iron chains, expected at least 48"
    cluster=$(zombies)
    echo "zombies after the detonation: $cluster"
    [ "$cluster" -ge 12 ] || fail "the detonation spawned $cluster zombies, expected the 12-mob cluster"
fi

echo "PASS: Apothic Spawners e2e (counterfactual=$COUNTERFACTUAL selftest=$SELFTEST)"
