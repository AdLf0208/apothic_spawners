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
#   SELFTEST=1 tools/e2e.sh         inverts the modifier-click assertion; it must
#                                  fail and say "(selftest, must fail)".
#   SELFTEST=click|explosion       the same inversion for one named family; a
#                                  named leg says "(selftest: must fail)".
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
# messages are newest-first: head -1 is the newest reply for this position.
block_data() { say "data get block $1 $2 $3"; ctl wait 5; ctl messages 200 | jq -r '.chat[]' | grep -o -- "$1, $2, $3 has the following block data: {.*}" | head -1; }
block_int() { # x y z key
    block_data "$1" "$2" "$3" | grep -o "$4: -\?[0-9]*" | tail -1 | awk '{print $2}'
}
block_value() { # x y z path: one saved-data value, read from the newest reply
    say "data get block $1 $2 $3 $4" >/dev/null
    ctl wait 10 >/dev/null
    ctl messages 200 | jq -r '.chat[]' | grep -o -- 'has the following block data: .*$' | head -1 | sed 's/has the following block data: //'
}
wait_value() { # x y z path want: retry the read while a chat reply may lag
    local got tries=0
    while :; do
        got=$(block_value "$1" "$2" "$3" "$4")
        echo "read $4=$got (want $5)"
        [ "$got" = "$5" ] && return 0
        tries=$((tries + 1))
        [ "$tries" -ge 3 ] && return 1
        ctl wait 20 >/dev/null
    done
}
take_item() { # item: move the first stack of it to hotbar 0 and select it
    local item=$1 s
    s=$(ctl inventory | jq -r --arg i "$item" '[.hotbar[],.main[]] | map(select(.item==$i))[0].slot')
    echo "$item slot: $s"
    [ -n "$s" ] && [ "$s" != "null" ] || fail "$item is not in the inventory"
    ctl command "item replace entity @s hotbar.0 from entity @s container.$s"
    # /item replace from the same inventory can leave the source stack behind.
    [ "$s" = "0" ] || ctl command "item replace entity @s container.$s with minecraft:air"
    ctl select 1 >/dev/null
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
# Stand next to the block first: a client-side tp in survival can be refused,
# and the drop's pickup delay needs the player already in reach.
ctl command "tp @s 1.5 100 0.5"
ctl wait 4
ctl break 0 100 0
ctl wait 20
ctl collect 4
ctl wait 10
drops=$(count_item apothic_spawners:spawner)
echo "spawner items: $drops"
[ "$drops" -ge 1 ] || fail "the silk-touch break dropped no Apothic Spawner"
[ "$(block_name 0 100 0)" = "minecraft:air" ] || fail "the spawner is still at 0 100 0"

take_item apothic_spawners:spawner
# Stand square to the target so the floor's top face is a clean ray hit.
ctl command "tp @s 4.5 100 3.5"
ctl wait 4
ctl place 4 100 0
ctl wait 10
placed=$(block_name 4 100 0)
echo "placed: $placed"
[ "$placed" = "apothic_spawners:spawner" ] || fail "the dropped spawner placed as $placed"
left=$(count_item apothic_spawners:spawner)
echo "spawner items after placing: $left"
[ "$left" = "0" ] || fail "placing the spawner left $left behind in the inventory"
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

echo "== NEW: the vanilla-spawner bridge (silk-touch drop, in-place conversion) =="
ctl command "gamemode creative @s"
ctl command "kill @e[type=!minecraft:player]"
ctl setblock 4 100 0 minecraft:air
ctl wait 5
# A vanilla spawner with its own settings, away from the blast area.
ctl setblock 10 100 -4 minecraft:spawner
ctl command "data merge block 10 100 -4 {SpawnData:{entity:{id:\"minecraft:zombie\"}},MinSpawnDelay:300,MaxSpawnDelay:900,SpawnCount:3,MaxNearbyEntities:8,RequiredPlayerRange:24,SpawnRange:5,Delay:1200}"
ctl wait 5
vanilla=$(block_data 10 100 -4)
echo "vanilla spawner data: $vanilla"
echo "$vanilla" | grep -q 'MinSpawnDelay: 300' || fail "the vanilla spawner did not take its settings (control): $vanilla"
# Silk-touch break: a vanilla spawner drops our item carrying its settings.
ctl command "item replace entity @s hotbar.0 with minecraft:diamond_pickaxe"
ctl select 1 >/dev/null
ctl wait 10
ctl enchant minecraft:silk_touch 1 >/dev/null
ctl wait 4
ctl command "gamemode survival @s"
ctl command "tp @s 10.5 100 -3.5"
ctl wait 4
ctl break 10 100 -4
ctl wait 10
ctl collect 4
ctl wait 10
bridge_items=$(count_item apothic_spawners:spawner)
echo "apothic spawner items from a vanilla spawner: $bridge_items"
[ "$bridge_items" -ge 1 ] || fail "the silk-touch break of a vanilla spawner dropped no Apothic Spawner"
# Placing it restores the vanilla settings as ours.
take_item apothic_spawners:spawner
ctl place 12 100 -4
ctl wait 10
placed=$(block_name 12 100 -4)
echo "bridged spawner placed: $placed"
[ "$placed" = "apothic_spawners:spawner" ] || fail "the bridged spawner placed as $placed"
bridge_left=$(count_item apothic_spawners:spawner)
echo "spawner items after the bridge place: $bridge_left"
[ "$bridge_left" = "0" ] || fail "the bridge place left $bridge_left spawner items"
bridged=$(block_data 12 100 -4)
echo "bridged spawner data: $bridged"
for pair in "min_delay: 300" "max_delay: 900" "spawn_count: 3" "max_nearby: 8" "player_range: 24" "spawn_range: 5" 'mob: "minecraft:zombie"'; do
    echo "$bridged" | grep -qF "$pair" || fail "the bridged spawner lost $pair: $bridged"
done
bridged_delay=$(block_int 12 100 -4 delay)
echo "bridged delay: $bridged_delay"
awk -v d="$bridged_delay" 'BEGIN { exit !(d > 500 && d <= 1200) }' || fail "the bridged delay is $bridged_delay, expected the carried countdown (501..1200)"
ctl setblock 12 100 -4 minecraft:air
# In-place conversion: our item on a vanilla spawner, consumed in survival.
ctl setblock 14 100 -4 minecraft:spawner
ctl command "data merge block 14 100 -4 {SpawnData:{entity:{id:\"minecraft:skeleton\"}},MinSpawnDelay:250,MaxSpawnDelay:850,SpawnCount:2,MaxNearbyEntities:7,RequiredPlayerRange:20,SpawnRange:3,Delay:1500}"
ctl wait 5
# Control: a non-bridge item leaves the vanilla spawner vanilla.
ctl command "item replace entity @s hotbar.0 with minecraft:stick"
ctl select 1 >/dev/null
ctl command "tp @s 14.5 100 -2.5"
ctl wait 10
ctl interact 14 100 -4 up
ctl wait 6
[ "$(block_name 14 100 -4)" = "minecraft:spawner" ] || fail "a stick click replaced the vanilla spawner"
ctl command "item replace entity @s hotbar.0 with apothic_spawners:spawner"
ctl select 1 >/dev/null
ctl wait 10
items_before=$(count_item apothic_spawners:spawner)
ctl interact 14 100 -4 up
ctl wait 6
converted=$(block_name 14 100 -4)
items_after=$(count_item apothic_spawners:spawner)
echo "converted: $converted (spawner items $items_before -> $items_after)"
[ "$converted" = "apothic_spawners:spawner" ] || fail "our item did not convert the vanilla spawner: $converted"
[ "$items_before" = "1" ] || fail "the spawner item was not in the hand: $items_before"
[ "$items_after" = "0" ] || fail "the conversion did not consume one spawner item: $items_after left"
converted_data=$(block_data 14 100 -4)
echo "converted data: $converted_data"
for pair in "min_delay: 250" "max_delay: 850" "spawn_count: 2" "max_nearby: 7" "player_range: 20" "spawn_range: 3" 'mob: "minecraft:skeleton"'; do
    echo "$converted_data" | grep -qF "$pair" || fail "the converted spawner lost $pair: $converted_data"
done
ctl setblock 14 100 -4 minecraft:air

echo "== NEW: every modifier item changes its one stat and is consumed =="
ctl command "gamemode creative @s"
ctl wait 4
ctl setblock 8 100 0 apothic_spawners:spawner
ctl command "tp @s 8.5 100 2.5"
ctl wait 5
# Control: a non-modifier changes no stat and is not consumed.
ctl command "item replace entity @s hotbar.0 with minecraft:stick"
ctl select 1 >/dev/null
ctl wait 10
ctl interact 8 100 0 up
ctl wait 6
wait_value 8 100 0 min_delay 200 || fail "a non-modifier click changed min_delay"
sticks=$(count_item minecraft:stick)
echo "sticks after the control click: $sticks"
[ "$sticks" = "1" ] || fail "a non-modifier click consumed the item: $sticks sticks left"
# Survival: each of the 16 modifier items applies its exact upstream delta and
# is consumed. One spawner accumulates them: every item touches its own stat.
ctl command "gamemode survival @s"
modifier() { # item stat want
    local item=$1 stat=$2 want=$3 before after
    ctl command "item replace entity @s hotbar.0 with $item"
    ctl select 1 >/dev/null
    ctl wait 10
    before=$(count_item "$item")
    [ "$before" = "1" ] || fail "the $item stack was not in the hand: $before"
    ctl interact 8 100 0 up
    ctl wait 6
    if [ "$SELFTEST" = 1 ] || [ "$SELFTEST" = click ]; then
        marker='(selftest: must fail)'
        [ "$SELFTEST" = 1 ] && marker='(selftest, must fail)'
        if wait_value 8 100 0 "$stat" "$want"; then
            echo "$marker the $item click set $stat=$want; the inverted expectation (unchanged) does not hold" >&2
            exit 1
        fi
        fail "SELFTEST=$SELFTEST could not invert the $item click: $stat never reached $want"
    fi
    wait_value 8 100 0 "$stat" "$want" || fail "the $item click did not set $stat to $want"
    after=$(count_item "$item")
    echo "$item: $stat -> $want, item $before -> $after"
    [ "$after" = "0" ] || fail "the $item click did not consume the item: $after left"
}
modifier minecraft:sugar min_delay 190
modifier minecraft:clock max_delay 780
modifier minecraft:fermented_spider_eye spawn_count 6
modifier minecraft:ghast_tear max_nearby 8
modifier minecraft:prismarine_crystals player_range 20
modifier minecraft:piston spawn_range 6
modifier minecraft:pointed_dripstone initial_health 0.95f
modifier minecraft:echo_shard echoing 1
modifier minecraft:nether_star ignore_players 1b
modifier minecraft:conduit ignore_conditions 1b
modifier minecraft:comparator redstone_control 1b
modifier minecraft:soul_lantern ignore_light 1b
modifier minecraft:chorus_fruit no_ai 1b
modifier minecraft:golden_dandelion youthful 1b
modifier minecraft:campfire burning 1b
modifier minecraft:white_wool silent 1b
# Quartz in the offhand inverts the same click (sugar: min_delay back to 200).
ctl command "item replace entity @s weapon.offhand with minecraft:quartz"
ctl command "item replace entity @s hotbar.0 with minecraft:sugar"
ctl select 1 >/dev/null
ctl wait 10
ctl interact 8 100 0 up
ctl wait 6
wait_value 8 100 0 min_delay 200 || fail "the quartz offhand did not invert the modifier"
ctl command "item replace entity @s weapon.offhand with minecraft:air"
ctl command "gamemode creative @s"
ctl setblock 8 100 0 minecraft:air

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
if [ "$SELFTEST" = explosion ]; then
    # The counterfactual: without the sparing hook the blast destroys the
    # spawner. This inverted expectation must NOT hold, and the run must fail.
    if [ "$after_blast" = "apothic_spawners:spawner" ]; then
        echo "(selftest: must fail) the spawner survived the blast; the inverted expectation (destroyed) does not hold" >&2
        exit 1
    fi
    echo "selftest inversion held: the spawner was destroyed by the blast"
else
    [ "$after_blast" = "apothic_spawners:spawner" ] || fail "the explosion destroyed the spawner instead of making it unstable"
    [ -n "${unstable:-}" ] && [ "$unstable" -ge 0 ] || fail "the explosion did not start the countdown (unstable_ticks=${unstable:-none})"
fi
ctl wait 100
if [ "$SELFTEST" != explosion ]; then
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
