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
#   6. NEW: the contained mob's spawn egg is drawn spinning inside the
#      spawner: offscreen frames of an empty cage, a zombie's egg and a mob
#      with no egg item must differ (then not differ): the egg is the game's
#      own item model, resolved at runtime, and a mob the item registry has
#      no egg for draws nothing (no entity model table is carried).
#   7. NEW: the spin follows the block entity's saved countdown, not the
#      average configured delay: over 227 ticks delay 1600 turns 181 degrees
#      and delay 800 turns 110, where the average would turn both ~3 (a
#      near-full turn, so the frames would nearly coincide).
#  8. NEW: a vanilla spawner caught in a blast is converted to ours in place
#      and armed, not destroyed: it counts down and detonates with the same
#      12-mob cluster and 48-64 loot as our own spawner (upstream replaces the
#      vanilla block entity, so an upstream vanilla spawner would go unstable).
#  9. NEW: the capturing enchantment: a mob killed by a weapon carrying it
#      drops its spawn egg (0.005 a level; 200 levels are certain), a plain
#      sword captures nothing, and a blacklisted mob is never captured.
#  10. NEW: a blacklisted spawn egg is refused on a spawner (the carried
#      apothic_spawners:blacklisted_from_spawners tag): the elder guardian egg
#      leaves the mob and the stack, the zombie egg sets the mob and is spent,
#      on our spawner and on the vanilla bridge.
#  11. NEW: a blacklisted spawn egg's tooltip carries the banned line: with
#      the cursor on the elder guardian egg's slot the tooltip is one text
#      line taller than the zombie egg's (the global item_tooltip hook).
#  12. NEW: the spawner item's own stats tooltip follows Shift: a spawner
#      stack carrying saved stats shows the stat lines while Shift is held
#      and one hint line without it.
#  13. NEW: a modifier item's own tooltip names the stat it changes and its
#      declared bounds: sugar's tooltip is at least two text lines taller
#      than a plain stick's, and quartz in the offhand describes the inverse
#      (its own bounds plus the kept catalyst).
#  14. NEW: the config file (ASConfig): the game reads
#      config/apothic_spawners/apothic_spawners.cfg (the pin's folder rule;
#      upstream's apotheosis folder is not this mod's) at launch and on every
#      change: Spawner Silk Level 0 harvests with a plain tool, 1 needs silk
#      touch; Spawner Silk Damage sets the wear; Spawners Drop Empty clears the
#      dropped stack's mob and countdown; Entity Despawn Delay keeps
#      spawner-spawned mobs from despawning.
#  15. NEW: echoing: a spawner-spawned mob carries the spawner's echoing level,
#      and at its death its loot table is rolled once more per level and its
#      dropped experience is multiplied by 1 + level: an echoing-3 cow drops at
#      least 4 beef and 4 experience where a plain cow drops at most 3 of each.
#  16. NEW: the no-AI "movable" mob: a spawner stamps apotheosis.movable on the
#      no-AI mobs it makes; a no-AI flagged mob refuses its own ender teleport,
#      /tp and /spreadplayers (a tagged AI mob, armor stand or player still
#      moves), and a split passes the flag to the children.
#  17. NEW: /spreadplayers: the spread_players_teleport hook refuses a no-AI
#      movable mob too: a flagged zombie stays at 28 0 while the control is
#      spread into the maxRange square around 40 0.
#   COUNTERFACTUAL=1 tools/e2e.sh   skips step 3's modifiers.
#   SELFTEST=1 tools/e2e.sh         inverts the newest family (ignore_light:
#                                  the flagged daylight spawner is expected NOT
#                                  to spawn a zombie); it must fail and say
#                                  "(selftest, must fail)".
#   SELFTEST=click|explosion|display|spin|bridge|capture|egg|tooltip|stats|modifier|config|echoing|movable|tp|tp-scope|spread|ignore
#                                  the same inversion for one named family; a
#                                  named leg says "(selftest: must fail)".
#
# Needs a display for its screenshots: the hosted e2e job runs it --offscreen
# under Xvfb with lavapipe, and SHOT_DIR is where the PNGs land (the workflow
# uploads them as e2e-shots-<runid>).
set -euo pipefail
set -x

CLONE=${CLONE:-$(cd "$(dirname "$0")/.." && pwd)}
PORT=${PORT:-$CLONE}
CTL=${CTL:-$PORT/target/horizon-cargo/fast/horizon-ctl}
GAME=${GAME:-$PORT/target/horizon-cargo/fast/horizon-client}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
E2E_TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$E2E_TMP/apothic-spawners-e2e.sock}
SHOT_DIR=${SHOT_DIR:-$E2E_TMP/apothic-spawners-shots}
COUNTERFACTUAL=${COUNTERFACTUAL:-0}
NEGATIVE=${NEGATIVE:-0}
SELFTEST=${SELFTEST:-0}
# Least pixels the contained mob must change versus an empty cage.
DISPLAY_MIN=${DISPLAY_MIN:-80}
# Least pixels a 227-tick span must change at delay 1600/800 (181/110 degrees):
# the average delay would draw ~3 degrees, a near-full turn, and nearly nothing.
SPIN_MIN=${SPIN_MIN:-150}

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

SCRATCH=$(mktemp -d "$E2E_TMP/apothic-spawners-home.XXXXXX")
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")" "$SHOT_DIR"
rm -f "$SOCK"
cd "$SCRATCH"

# The port's config file, in the game folder's config/ (the pin binds a mod's
# config files to its own folder, so it is apothic_spawners/apothic_spawners.cfg,
# not upstream's apotheosis/apothic_spawners.cfg; same format and keys).
CONFIG_FILE_PATH=$HORIZON_HOME/config/apothic_spawners/apothic_spawners.cfg
write_config() { # silk_level silk_damage drop_empty despawn_delay
    mkdir -p "$(dirname "$CONFIG_FILE_PATH")"
    local tmp
    # Written beside and renamed, so the game's once-a-second poll never reads
    # half a file.
    tmp=$(mktemp "$(dirname "$CONFIG_FILE_PATH")/.apothic_spawners.XXXXXX")
    {
        printf '[general]\n'
        printf '    Spawner Silk Level = %s\n' "$1"
        printf '    Spawner Silk Damage = %s\n' "$2"
        printf '    Spawners Drop Empty = %s\n' "$3"
        printf '    Entity Despawn Delay = %s\n' "$4"
    } > "$tmp"
    mv "$tmp" "$CONFIG_FILE_PATH"
}
reload_config() { # write_config's arguments, then wait out the poll
    write_config "$@"
    sleep 2
    ctl wait 10 >/dev/null
}

# Before launch: Spawner Silk Level = 0 (a plain tool harvests; the default 1
# needs silk touch), no extra silk damage, no empty drop, the default despawn
# delay. The config phase at the end asserts this file was read.
write_config 0 0 false 600

ctl() { "$CTL" --socket "$SOCK" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
say() { ctl chat "/$1"; }
count_item() { ctl inventory | jq -r --arg i "$1" '[.counts[$i] // 0] | add'; }
# Iron chains still lying on the ground as dropped items (the entities reply's
# item stacks), so loot a mob took is counted again once a kill drops it back.
ground_chains() { ctl entities 32 | jq '[.entities[] | select(.kind == "item" and .item.item == "minecraft:iron_chain") | .item.count] | add // 0'; }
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
# The held stack's damage (0 when it is undamaged or absent).
held_damage() { ctl inventory | jq -r '.held.damage // 0'; }
# A silk-touch diamond pickaxe in the hand, given whole (one deterministic
# command) instead of enchanted at runtime.
silk_pickaxe() {
    ctl command "item replace entity @s hotbar.0 with minecraft:diamond_pickaxe[minecraft:enchantments={\"minecraft:silk_touch\":1}]" >/dev/null
    ctl select 1 >/dev/null
    ctl wait 5 >/dev/null
}
# Whether a server-side lookup finds the selector: the newest chat reply is a
# /data get answer. (Commands see every loaded entity; the client only tracks
# what is near the player.) Messages are newest-first.
entity_exists() { # selector
    ctl command "data get entity $1 Pos" >/dev/null
    ctl wait 10 >/dev/null
    local newest
    newest=$(ctl messages 50 | jq -r '.chat[0] // ""')
    case "$newest" in
        *"has the following entity data"*) return 0 ;;
        *) return 1 ;;
    esac
}
# One entity value from its newest chat reply (`/data get entity`).
entity_value() { # selector path
    say "data get entity $1 $2" >/dev/null
    ctl wait 10 >/dev/null
    ctl messages 200 | jq -r '.chat[]' | grep -o -- 'has the following entity data: .*$' | head -1 | sed 's/has the following entity data: //'
}
# Whether an entity matches SELECTOR within RADIUS of a point: the game runs a
# marker say only when the conditional entity test holds. SELECTOR must end
# with `]` (the distance option is inserted before it).
near() { # selector x y z radius -> yes/no
    local selector="${1%]},distance=..$5]"
    local marker="NEAR_$$_$RANDOM" out
    say "execute positioned $2 $3 $4 if entity $selector run say $marker" >/dev/null
    ctl wait 10 >/dev/null
    # Collect first: under `set -o pipefail` a `jq | grep -q` pipeline reads as
    # a failure whenever grep finds the marker and exits early (jq gets
    # SIGPIPE and the pipeline takes jq's status), so a match was reported no.
    out=$(ctl messages 100 | jq -r '.chat[]' || true)
    if printf '%s\n' "$out" | grep -q "$marker"; then echo yes; else echo no; fi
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
pixel_diff() { # a.png b.png fx0 fy0 fx1 fy1: differing pixels in the fractional region
    python3 - "$@" <<'PY'
import sys
from PIL import Image
a = Image.open(sys.argv[1]).convert("RGB")
b = Image.open(sys.argv[2]).convert("RGB")
if a.size != b.size:
    print(f"size-mismatch {a.size} {b.size}", file=sys.stderr)
    sys.exit(2)
w, h = a.size
fx0, fy0, fx1, fy1 = (float(v) for v in sys.argv[3:7])
box = (int(w * fx0), int(h * fy0), int(w * fx1), int(h * fy1))
pa, pb = a.load(), b.load()
n = 0
for y in range(box[1], box[3]):
    for x in range(box[0], box[2]):
        ca, cb = pa[x, y], pb[x, y]
        if abs(ca[0] - cb[0]) + abs(ca[1] - cb[1]) + abs(ca[2] - cb[2]) > 60:
            n += 1
print(n)
PY
}
tooltip_height() { # png baseline slot_gui_x slot_gui_y gui_w [above] [below]: the tooltip box's height in px
    # The inventory panel is 176 GUI px wide with slot 27 at (8, 84): scan the
    # panel right of the slot and above/below its anchor, where the only pixels
    # differing from a no-tooltip baseline are the tooltip itself (the world
    # behind the panel cannot move the measurement). above/below widen the scan
    # for a multi-line tooltip; the defaults keep the one-line measurements.
    python3 - "$@" <<'PY'
import sys
from PIL import Image
png, base = sys.argv[1], sys.argv[2]
sx, sy, gui_w = (float(v) for v in sys.argv[3:6])
above = float(sys.argv[6]) if len(sys.argv) > 6 else 30.0
below = float(sys.argv[7]) if len(sys.argv) > 7 else 45.0
a = Image.open(png).convert("RGB")
b = Image.open(base).convert("RGB")
if a.size != b.size:
    print("size-mismatch", file=sys.stderr)
    sys.exit(2)
w, h = a.size
scale = w / gui_w
x0, x1 = int((sx + 24) * scale), int((sx - 8 + 176) * scale)
y0, y1 = max(0, int((sy - above) * scale)), min(h, int((sy + below) * scale))
pa, pb = a.load(), b.load()
rows = []
for y in range(y0, y1):
    for x in range(x0, x1):
        ca, cb = pa[x, y], pb[x, y]
        if abs(ca[0] - cb[0]) + abs(ca[1] - cb[1]) + abs(ca[2] - cb[2]) > 60:
            rows.append(y)
            break
print(max(rows) - min(rows) + 1 if rows else 0)
PY
}

cleanup() { # [rc]: on failure print the game's own log before the scratch goes
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    if [ "${1:-0}" -ne 0 ] 2>/dev/null; then
        for log in "$HORIZON_HOME/logs/latest.log" "$SCRATCH/logs/latest.log" "$SCRATCH/game/logs/latest.log"; do
            [ -f "$log" ] || continue
            echo "== $log (tail, the game exited) =="
            tail -150 "$log"
        done
        for crash in "$HORIZON_HOME"/crash-reports/*.txt "$SCRATCH"/crash-reports/*.txt "$SCRATCH/game"/crash-reports/*.txt; do
            [ -f "$crash" ] || continue
            echo "== $crash (tail) =="
            tail -80 "$crash"
        done
    fi
    rm -rf "$SCRATCH" || true
}
finish() { local rc=$?; cleanup "$rc"; echo "EXIT:$rc"; return $rc; }
trap finish EXIT

echo "== launch (creative world ApothicSpawnersE2E, package installed) =="
"$CTL" --socket "$SOCK" launch \
    --game "$GAME" --world ApothicSpawnersE2E --seed 20261105 --creative --offscreen --wait \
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

echo "== the contained mob is drawn spinning inside the spawner =="
# Offscreen frames from a fixed camera: the same spawner, first with no mob,
# then with a zombie. The cage draws the mob's spawn egg -- the game's own item
# model, resolved at runtime. Command feedback is off (the chat would otherwise
# differ between the frames) and the camera stands close enough that the egg is
# visible inside the cage.
ctl command "gamemode creative @s"
ctl command "gamerule send_command_feedback false"
ctl command "kill @e[type=!minecraft:player]"
ctl setblock 0 100 0 apothic_spawners:spawner
ctl command "data merge block 0 100 0 {mob:\"\",delay:2000}"
ctl tp 0.5 100 2.5
ctl wait 4
ctl look-at block 0 100 0
# Let the tutorial toast and the last feedback lines fade out before the frame.
ctl wait 230
aim=$(ctl status | jq -r '.target.block // "none"')
echo "crosshair target: $aim"
[ "$aim" = "apothic_spawners:spawner" ] || fail "the camera does not aim at the spawner: $aim"
ctl screenshot "$SHOT_DIR/display-empty.png"
ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",delay:2000}"
ctl wait 30
ctl screenshot "$SHOT_DIR/display-zombie.png"
# The egg is a flat quad: the spin can catch it edge-on in one frame, so a
# second frame 20 ticks later (a quarter turn at this delay) is measured too.
ctl wait 20
ctl screenshot "$SHOT_DIR/display-zombie2.png"
ls -l "$SHOT_DIR"
[ -s "$SHOT_DIR/display-empty.png" ] || fail "the empty-cage screenshot was not written"
[ -s "$SHOT_DIR/display-zombie.png" ] || fail "the zombie's egg screenshot was not written"
[ -s "$SHOT_DIR/display-zombie2.png" ] || fail "the second zombie egg screenshot was not written"
# The egg is a few hundred lit pixels inside the cage; the empty cage is the
# differential baseline, so a missing or misplaced draw gives ~0.
drawn=$(pixel_diff "$SHOT_DIR/display-zombie.png" "$SHOT_DIR/display-empty.png" 0.40 0.35 0.60 0.65)
second=$(pixel_diff "$SHOT_DIR/display-zombie2.png" "$SHOT_DIR/display-empty.png" 0.40 0.35 0.60 0.65)
echo "display pixels differing (zombie egg vs empty cage): $drawn / $second (min $DISPLAY_MIN, best taken)"
if [ "$second" -gt "$drawn" ]; then drawn=$second; fi
if [ "$SELFTEST" = display ]; then
    # Counterfactual: pretend the draw is disabled and expect an empty cage.
    # The zombie is actually drawn, so this inverted expectation must not hold.
    marker='(selftest: must fail)'
    if [ "$drawn" -gt "$DISPLAY_MIN" ]; then
        echo "FAIL: $marker the zombie frame differs from the empty cage in $drawn px (min $DISPLAY_MIN); the inverted expectation (draw disabled) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the display: nothing was drawn ($drawn px)"
fi
[ "$drawn" -gt "$DISPLAY_MIN" ] || fail "the contained mob's egg was not drawn: $drawn pixels differ from an empty cage (min $DISPLAY_MIN)"

echo "== NEW: a mob with no spawn egg draws nothing (the runtime lookup) =="
# The same spawner and camera: a mob the item registry has no egg for
# (`mymod:golem` names no item) must leave the cage empty -- the draw comes
# from the game's item registry at runtime, not from a species table.
ctl command "data merge block 0 100 0 {mob:\"mymod:golem\",delay:2000}"
ctl wait 30
ctl screenshot "$SHOT_DIR/display-noegg.png"
[ -s "$SHOT_DIR/display-noegg.png" ] || fail "the no-egg screenshot was not written"
none=$(pixel_diff "$SHOT_DIR/display-noegg.png" "$SHOT_DIR/display-empty.png" 0.40 0.35 0.60 0.65)
echo "display pixels differing (no egg item vs empty cage): $none (want 0)"
[ "$none" -eq 0 ] || fail "a mob with no spawn egg drew something: $none pixels"
ctl command "gamerule send_command_feedback true"
ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",delay:2000}"

echo "== NEW: the spin follows the saved countdown =="
# BaseSpawner.clientTick turns the display by 1000/(spawnDelay + 200) degrees
# a tick, and spawnDelay is the countdown saved in the block entity -- not the
# average of the configured bounds. The drawn egg has no animation but the
# turn, so the only thing that can move between two frames is the spin. The
# draw is floor(clock) * degrees, so a span of 227 ticks gives a turn that the
# two delays separate sharply: 181 degrees at delay 1600, 110 at delay 800,
# while the average delay (500) would give both about 3 degrees -- a near-full
# turn, so the frames would nearly coincide. Redstone control is on with no
# redstone near, so the countdown stays at the merged value and no mob spawns.
ctl command "data merge block 0 100 0 {youthful:0b,mob:\"minecraft:enderman\",min_delay:200,max_delay:800,redstone_control:1b,delay:50}"
ctl tp 0.5 100 2.5
ctl wait 4
ctl look-at block 0 100 0
ctl wait 20
spin_probe() { # delay: sets SPIN_DIFF to the pixels changed over 227 ticks
    local delay=$1 a=$SHOT_DIR/spin-$1-a.png b=$SHOT_DIR/spin-$1-b.png
    ctl command "data merge block 0 100 0 {delay:$delay}" >/dev/null
    ctl wait 20 >/dev/null
    ctl screenshot "$a" >/dev/null
    ctl wait 227 >/dev/null
    ctl screenshot "$b" >/dev/null
    [ -s "$a" ] || fail "the spin-$delay-a screenshot was not written"
    [ -s "$b" ] || fail "the spin-$delay-b screenshot was not written"
    SPIN_DIFF=$(pixel_diff "$a" "$b" 0.40 0.35 0.60 0.65)
}
spin_probe 1600
from_1600=$SPIN_DIFF
spin_probe 800
from_800=$SPIN_DIFF
echo "spin pixels over 227 ticks: delay 1600 -> $from_1600, delay 800 -> $from_800 (min $SPIN_MIN)"
if [ "$SELFTEST" = spin ]; then
    marker='(selftest: must fail)'
    if [ "$from_1600" -gt "$SPIN_MIN" ] && [ "$from_800" -gt "$SPIN_MIN" ]; then
        echo "FAIL: $marker the countdown chose the turn (delay 1600: $from_1600 px, delay 800: $from_800 px, min $SPIN_MIN); the inverted expectation (the same turn) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the spin: delay 1600 -> $from_1600 px, delay 800 -> $from_800 px"
fi
# 227 ticks are 181 degrees at 1600 (not a whole turn) and 110 at 800.
[ "$from_1600" -gt "$SPIN_MIN" ] || fail "delay 1600 drew no turn over 227 ticks: $from_1600 pixels differ (min $SPIN_MIN)"
[ "$from_800" -gt "$SPIN_MIN" ] || fail "delay 800 drew no turn over 227 ticks: $from_800 pixels differ (min $SPIN_MIN)"
ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",min_delay:200,max_delay:800,redstone_control:0b,delay:2000}"

# The setup spawns in this script set ignore_light:1b so they do not depend on
# vanilla's random darkness roll (which refuses ~47% of surface candidates at
# midnight); the spawn-light rule itself is tested in the ignore phase below.
if [ "$COUNTERFACTUAL" = 1 ]; then
    echo "== counterfactual: default stats =="
    ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",delay:1,ignore_light:1b}"
else
    echo "== the configured stats (modifier items are covered by the runtime tests) =="
    ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",min_delay:190,max_delay:800,no_ai:1b,silent:1b,youthful:1b,burning:1b,ignore_players:1b,initial_health:0.9f,ignore_light:1b,delay:1}"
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
# Vanilla's monster light rule rolls nextInt(32) against the sky light for
# each candidate, so a due tick at midnight on the surface misses all four
# candidates ~5% of the time (0.469^4): re-arm the countdown a few times
# (bounded) rather than call one unlucky roll a failure.
spawned=0
for spawn_attempt in 1 2 3 4; do
    ctl command "data merge block 0 100 0 {delay:1}"
    ctl wait 60
    spawned=$(zombies)
    [ "$spawned" -ge 1 ] && break
    echo "no zombie after spawn attempt $spawn_attempt; re-arming the spawner"
done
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
    if [ "$SELFTEST" = click ]; then
        if wait_value 8 100 0 "$stat" "$want"; then
            echo "(selftest: must fail) the $item click set $stat=$want; the inverted expectation (unchanged) does not hold" >&2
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
    cluster=$(zombies)
    echo "zombies after the detonation: $cluster"
    [ "$cluster" -ge 12 ] || fail "the detonation spawned $cluster zombies, expected the 12-mob cluster"
    # The cluster stands in the loot and a zombie can take a chain. A killed
    # mob drops what it picked up (the pin gives picked-up equipment a
    # guaranteed drop), so clear the cluster and collect again; the assertion
    # counts the inventory plus what is still on the ground, the rolled loot.
    ctl command "kill @e[type=minecraft:zombie]"
    ctl wait 15
    ctl collect 16
    ctl wait 10
    ctl collect 16
    ctl wait 10
    chains=$(count_item minecraft:iron_chain)
    ground=$(ground_chains)
    echo "iron chains collected: $chains (on the ground: $ground)"
    [ $((chains + ground)) -ge 48 ] || fail "the unstable loot table gave $((chains + ground)) iron chains, expected at least 48"
fi

echo "== NEW: a vanilla spawner in a blast is converted and armed, not destroyed =="
# Upstream replaces the vanilla spawner's block entity, so a vanilla spawner
# caught in a blast goes unstable and detonates like ours. The bridge converts
# it in place and starts the same 60-tick countdown; the blast spares it.
ctl command "gamemode creative @s"
ctl command "kill @e[type=!minecraft:player]"
# The previous phase's chains are in the inventory: start from none so the
# count below is this detonation's loot.
ctl command "clear @s minecraft:iron_chain"
ctl wait 10
ctl setblock 0 100 0 minecraft:air
ctl setblock 4 100 0 minecraft:air
# The previous detonation dug a bowl: rebuild the floor the TNT lands on.
ctl fill -16 90 -16 16 99 16 minecraft:stone
ctl setblock -4 100 0 minecraft:spawner
ctl command "data merge block -4 100 0 {SpawnData:{entity:{id:\"minecraft:zombie\"}},Delay:2000}"
ctl wait 5
vanilla_saved=$(block_data -4 100 0)
echo "vanilla spawner before the blast: $vanilla_saved"
echo "$vanilla_saved" | grep -q 'minecraft:zombie' || fail "the vanilla spawner did not take its spawn data (control): $vanilla_saved"
ctl tp 20 100 0
ctl wait 5
ctl command "summon minecraft:tnt -2 100 0 {fuse:20s}"
ctl wait 30
after_blast=$(block_name -4 100 0)
converted_unstable=$(block_int -4 100 0 unstable_ticks)
echo "spawner after the TNT blast: $after_blast, unstable_ticks: ${converted_unstable:-none}"
if [ "$SELFTEST" = bridge ]; then
    # The counterfactual: without the bridge the blast destroys the vanilla
    # spawner. It was converted, so this inverted expectation must NOT hold.
    if [ "$after_blast" = "apothic_spawners:spawner" ]; then
        echo "FAIL: (selftest: must fail) the vanilla spawner was converted and survived the blast; the inverted expectation (destroyed) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the bridge: the vanilla spawner was not converted ($after_blast)"
fi
[ "$after_blast" = "apothic_spawners:spawner" ] || fail "the blast did not convert the vanilla spawner: $after_blast"
[ -n "${converted_unstable:-}" ] && [ "$converted_unstable" -ge 0 ] && [ "$converted_unstable" -le 60 ] \
    || fail "the converted spawner is not counting down (unstable_ticks=${converted_unstable:-none}, want 0..=60)"
# One frame of the armed spawner: the cage still stands after the blast.
ctl tp 0 100 2.5
ctl wait 4
ctl look-at block -4 100 0
ctl wait 10
ctl screenshot "$SHOT_DIR/bridge-armed.png"
[ -s "$SHOT_DIR/bridge-armed.png" ] || fail "the bridge-armed screenshot was not written"
ctl tp 20 100 0
ctl wait 100
[ "$(block_name -4 100 0)" = "minecraft:air" ] || fail "the converted spawner did not detonate"
ctl tp 0 100 0
ctl wait 10
ctl collect 16
ctl wait 20
bridge_cluster=$(zombies)
echo "zombies after the converted detonation: $bridge_cluster"
[ "$bridge_cluster" -ge 12 ] || fail "the converted spawner spawned $bridge_cluster zombies, expected the 12-mob cluster"
# Same as the first detonation: the cluster can take chains, so it is cleared
# (a killed mob drops what it picked up) and the loot is counted on the player
# plus on the ground.
ctl command "kill @e[type=minecraft:zombie]"
ctl wait 15
ctl collect 16
ctl wait 10
ctl collect 16
ctl wait 10
bridge_chains=$(count_item minecraft:iron_chain)
bridge_ground=$(ground_chains)
echo "iron chains collected: $bridge_chains (on the ground: $bridge_ground)"
[ $((bridge_chains + bridge_ground)) -ge 48 ] || fail "the converted spawner's unstable loot gave $((bridge_chains + bridge_ground)) iron chains, expected at least 48"

echo "== NEW: the capturing enchantment drops the killed mob's spawn egg =="
# ASEvents.handleCapturing: a mob killed by a weapon carrying the capturing
# enchantment drops its spawn egg at value * level chance (0.005 a level).
# 200 levels make nextFloat() < 1 always true, so the drop is deterministic;
# a plain sword must capture nothing, and a blacklisted mob must not either.
ctl command "gamemode creative @s"
ctl command "kill @e[type=!minecraft:player]"
ctl command "clear @s" || true
# The entity checks below search around the player, and the collect walks of
# the previous phases can leave it far from the summon point: stand at the
# origin (creative, so the client teleport is not rubber-banded).
ctl tp 0 100 0
ctl wait 10
capturing_sword() {
    ctl command "give @s diamond_sword[minecraft:enchantments={\"apothic_spawners:capturing\":200}]" >/dev/null
    ctl wait 5
    if ! ctl inventory | jq -e '[.hotbar[],.main[]] | map(select(.item=="minecraft:diamond_sword")) | length > 0' >/dev/null; then
        echo "the capturing sword was not given; chat: $(chat_text)"
        # The pre-1.21.5 wrapper the item codec also reads, in case the direct map is refused.
        ctl command "give @s diamond_sword[minecraft:enchantments={levels:{\"apothic_spawners:capturing\":200}}]" >/dev/null
        ctl wait 5
    fi
    take_item minecraft:diamond_sword
    ctl wait 5
}
kill_and_count() { # mob nbt egg: sets BEFORE/AFTER to the egg count around one kill
    local mob=$1 nbt=$2 egg=$3
    ctl command "summon $mob 4 100 0 $nbt"
    ctl wait 5
    [ "$(ctl entities 16 "$mob" | jq -r '.entities | length')" -ge 1 ] \
        || fail "the $mob did not spawn"
    BEFORE=$(count_item "$egg")
    ctl command "damage @e[type=$mob,limit=1] 1000 minecraft:player_attack by @s from @s"
    ctl wait 20
    ctl tp 4.5 100 0.5
    ctl wait 5
    ctl collect 8
    ctl wait 10
    AFTER=$(count_item "$egg")
    echo "$mob killed: $egg $BEFORE -> $AFTER"
}
# The bridge detonation above dug a bowl around its spawner: rebuild the floor
# before summoning on it.
ctl fill -16 99 -16 16 99 16 minecraft:stone
ctl fill -16 100 -16 16 106 16 minecraft:air
capturing_sword
kill_and_count minecraft:zombie "{NoAI:1b,Silent:1b}" minecraft:zombie_spawn_egg
cap_before=$BEFORE
cap_after=$AFTER
if [ "$SELFTEST" = capture ]; then
    # The counterfactual: without the enchantment hook no egg drops. It did,
    # so this inverted expectation must NOT hold and the run must fail.
    if [ "$cap_after" -gt "$cap_before" ]; then
        echo "FAIL: (selftest: must fail) the capturing sword dropped the egg; the inverted expectation (none) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the capture: no egg dropped"
fi
[ "$cap_after" -eq $((cap_before + 1)) ] \
    || fail "the capturing sword dropped $((cap_after - cap_before)) eggs, expected exactly one"
# The differential: the same kill with a plain diamond sword captures nothing.
ctl command "clear @s" || true
ctl command "kill @e[type=!minecraft:player]"
ctl wait 5
ctl command "give @s diamond_sword" >/dev/null
ctl wait 5
take_item minecraft:diamond_sword
kill_and_count minecraft:zombie "{NoAI:1b,Silent:1b}" minecraft:zombie_spawn_egg
[ "$AFTER" -eq "$BEFORE" ] || fail "a plain diamond sword captured an egg ($BEFORE -> $AFTER)"
# The blacklist: an elder guardian is in the carried entity_type tag.
ctl command "clear @s" || true
ctl command "kill @e[type=!minecraft:player]"
ctl wait 5
ctl command "give @s minecraft:elder_guardian_spawn_egg" >/dev/null
ctl wait 5
guard_control=$(count_item minecraft:elder_guardian_spawn_egg)
echo "elder guardian egg item (control): $guard_control"
[ "$guard_control" = "1" ] \
    || fail "the elder guardian spawn egg is not an item; the blacklist assertion would be vacuous"
ctl command "clear @s minecraft:elder_guardian_spawn_egg"
capturing_sword
kill_and_count minecraft:elder_guardian "{NoAI:1b,Silent:1b}" minecraft:elder_guardian_spawn_egg
[ "$AFTER" -eq "$BEFORE" ] || fail "a blacklisted mob was captured ($BEFORE -> $AFTER)"

echo "== NEW: a blacklisted spawn egg is refused on a spawner =="
# ASEvents.handleUseItem: a spawn egg whose entity type is in
# apothic_spawners:blacklisted_from_spawners cannot be used on a spawner
# (upstream replaces every vanilla spawner's block entity, so this covers the
# bridge too). The elder guardian is in the carried tag; the zombie egg is the
# accepted control.
ctl command "gamemode survival @s"
ctl command "kill @e[type=!minecraft:player]"
ctl command "clear @s" || true
ctl wait 5
ctl tp 0.5 100 3.5
ctl setblock 0 100 0 apothic_spawners:spawner
ctl command "data merge block 0 100 0 {mob:\"minecraft:pig\",delay:2000,redstone_control:1b}"
ctl wait 5
spawner_mob() { block_data 0 100 0 | grep -o 'mob: "[^"]*"' | head -1; }
ctl command "give @s minecraft:elder_guardian_spawn_egg" >/dev/null
ctl wait 5
take_item minecraft:elder_guardian_spawn_egg
egg_before=$(count_item minecraft:elder_guardian_spawn_egg)
ctl interact 0 100 0 up
ctl wait 10
mob_after=$(spawner_mob)
egg_after=$(count_item minecraft:elder_guardian_spawn_egg)
echo "blacklisted egg: mob $mob_after, egg $egg_before -> $egg_after"
[ "$mob_after" = 'mob: "minecraft:pig"' ] || fail "the blacklisted egg changed the mob: $mob_after"
[ "$egg_after" = "$egg_before" ] || fail "the blacklisted egg was consumed: $egg_before -> $egg_after"
if [ "$SELFTEST" = egg ]; then
    # The counterfactual: without the blacklist check the egg is accepted. It
    # was refused, so this inverted expectation must NOT hold.
    marker='(selftest: must fail)'
    echo "FAIL: $marker the blacklisted egg was refused; the inverted expectation (accepted) does not hold" >&2
    exit 1
fi
# The control: a non-blacklisted egg sets the mob and is consumed.
ctl command "clear @s" || true
ctl command "data merge block 0 100 0 {mob:\"\"}"
ctl command "give @s minecraft:zombie_spawn_egg" >/dev/null
ctl wait 5
take_item minecraft:zombie_spawn_egg
ctl interact 0 100 0 up
ctl wait 10
zombie_after=$(spawner_mob)
zombie_left=$(count_item minecraft:zombie_spawn_egg)
echo "control egg: mob $zombie_after, egg left $zombie_left"
[ "$zombie_after" = 'mob: "minecraft:zombie"' ] || fail "the control egg did not set the mob: $zombie_after"
[ "$zombie_left" = "0" ] || fail "the control egg was not consumed (left $zombie_left)"
# The bridge: the same refusal on a vanilla spawner.
ctl tp 4.5 100 3.5
ctl setblock 4 100 0 minecraft:spawner
ctl command "data merge block 4 100 0 {SpawnData:{entity:{id:\"minecraft:pig\"}},Delay:2000}"
ctl wait 5
vanilla_saved=$(block_data 4 100 0)
echo "vanilla spawner before the egg: $vanilla_saved"
echo "$vanilla_saved" | grep -q 'minecraft:pig' || fail "the vanilla spawner did not take its spawn data (control): $vanilla_saved"
ctl command "give @s minecraft:elder_guardian_spawn_egg" >/dev/null
ctl wait 5
take_item minecraft:elder_guardian_spawn_egg
ctl interact 4 100 0 up
ctl wait 10
vanilla_after=$(block_data 4 100 0)
vanilla_egg=$(count_item minecraft:elder_guardian_spawn_egg)
echo "blacklisted egg on the vanilla spawner: $vanilla_after, egg left $vanilla_egg"
echo "$vanilla_after" | grep -q 'minecraft:pig' || fail "the blacklisted egg changed the vanilla spawner's mob: $vanilla_after"
[ "$vanilla_egg" = "1" ] || fail "the blacklisted egg was consumed by the vanilla spawner (left $vanilla_egg)"

echo "== NEW: a blacklisted spawn egg's tooltip carries the banned line =="
# ASEvents.handleTooltips (the global item_tooltip hook): a spawn egg whose mob
# is in the blacklist tag shows one more tooltip line than a plain egg. The
# tooltip draws for the slot under the cursor, and a carried stack hides it, so
# the egg is clicked once (pick up) and once more (put back) with a pause past
# the double-click window; click-at leaves the cursor on the slot. Slot 27 keeps
# the tooltip inside the inventory panel.
ctl command "gamemode survival @s"
ctl command "clear @s" || true
ctl command "item replace entity @s container.27 with minecraft:elder_guardian_spawn_egg"
ctl wait 5
ctl open-inventory >/dev/null
ctl wait 3
[ "$(ctl screen | jq -r '.screen')" = inventory ] || fail "open-inventory did not open the inventory"
ui=$(ctl ui)
gui_w=$(jq -r '.gui_size[0] // empty' <<<"$ui")
sx=$(jq -r '[.widgets[] | select(.id == "slot-27")][0].bounds[0] // empty' <<<"$ui")
sy=$(jq -r '[.widgets[] | select(.id == "slot-27")][0].bounds[1] // empty' <<<"$ui")
[ -n "$gui_w" ] && [ -n "$sx" ] && [ -n "$sy" ] || fail "no slot-27 in the inventory ui (gui $gui_w)"
cx=$(awk -v x="$sx" 'BEGIN{print x + 8}')
cy=$(awk -v y="$sy" 'BEGIN{print y + 8}')
echo "tooltip slot: $sx,$sy of a $gui_w-wide GUI -> click $cx,$cy"
# Park the cursor away from every slot, then take the no-tooltip baseline.
ctl click-at 5 5 >/dev/null
ctl wait 3
ctl screenshot "$SHOT_DIR/tooltip-baseline.png" >/dev/null
ctl click-at "$cx" "$cy" >/dev/null
ctl wait 10
ctl click-at "$cx" "$cy" >/dev/null
ctl wait 5
ctl screenshot "$SHOT_DIR/tooltip-banned.png" >/dev/null
ctl command "item replace entity @s container.27 with minecraft:zombie_spawn_egg"
ctl wait 5
ctl screenshot "$SHOT_DIR/tooltip-zombie.png" >/dev/null
for f in baseline banned zombie; do
    [ -s "$SHOT_DIR/tooltip-$f.png" ] || fail "the tooltip-$f screenshot was not written"
done
banned_h=$(tooltip_height "$SHOT_DIR/tooltip-banned.png" "$SHOT_DIR/tooltip-baseline.png" "$sx" "$sy" "$gui_w")
zombie_h=$(tooltip_height "$SHOT_DIR/tooltip-zombie.png" "$SHOT_DIR/tooltip-baseline.png" "$sx" "$sy" "$gui_w")
echo "tooltip height: banned $banned_h, zombie $zombie_h (one text line is 10)"
[ "$banned_h" -gt 0 ] || fail "the elder guardian egg drew no tooltip"
[ "$zombie_h" -gt 0 ] || fail "the zombie egg drew no tooltip"
[ "$banned_h" -ge "$((zombie_h + 10))" ] \
    || fail "the banned egg's tooltip is not one text line taller: banned $banned_h, zombie $zombie_h"
if [ "$SELFTEST" = tooltip ]; then
    # The counterfactual: without the tooltip line the two boxes are equal. The
    # banned box was taller, so this inverted expectation must NOT hold.
    echo "FAIL: (selftest: must fail) the banned egg's tooltip is one line taller ($banned_h vs $zombie_h); the inverted expectation (equal) does not hold" >&2
    exit 1
fi
ctl close >/dev/null

echo "== NEW: the spawner item's own stats tooltip follows Shift =="
# ApothSpawnerItem.appendHoverText: a spawner stack carrying saved data shows
# its stats while Shift is held (the six vanilla numbers always, the custom
# stats only when set), and one hint line otherwise. The stack is given with
# the same custom_data the silk-touch drop writes; the tooltip draws for the
# slot under the cursor, so it is clicked once (pick up) and once more (put
# back), and Shift is held for the third frame.
ctl command "gamemode survival @s"
ctl command "clear @s" || true
ctl command "gamerule send_command_feedback false"
ctl command "item replace entity @s container.27 with apothic_spawners:spawner[minecraft:custom_data={min_delay:190,max_delay:780,spawn_count:6,max_nearby:8,player_range:20,spawn_range:6}]"
ctl wait 5
ctl open-inventory >/dev/null
ctl wait 3
[ "$(ctl screen | jq -r '.screen')" = inventory ] || fail "open-inventory did not open the inventory"
ui=$(ctl ui)
gui_w=$(jq -r '.gui_size[0] // empty' <<<"$ui")
sx=$(jq -r '[.widgets[] | select(.id == "slot-27")][0].bounds[0] // empty' <<<"$ui")
sy=$(jq -r '[.widgets[] | select(.id == "slot-27")][0].bounds[1] // empty' <<<"$ui")
[ -n "$gui_w" ] && [ -n "$sx" ] && [ -n "$sy" ] || fail "no slot-27 in the inventory ui (gui $gui_w)"
cx=$(awk -v x="$sx" 'BEGIN{print x + 8}')
cy=$(awk -v y="$sy" 'BEGIN{print y + 8}')
ctl click-at 5 5 >/dev/null
ctl wait 3
ctl screenshot "$SHOT_DIR/stats-baseline.png" >/dev/null
ctl click-at "$cx" "$cy" >/dev/null
ctl wait 12
ctl click-at "$cx" "$cy" >/dev/null
ctl wait 5
ctl screenshot "$SHOT_DIR/stats-plain.png" >/dev/null
ctl key shift down
ctl wait 5
ctl screenshot "$SHOT_DIR/stats-shift.png" >/dev/null
ctl key shift up
for f in baseline plain shift; do
    [ -s "$SHOT_DIR/stats-$f.png" ] || fail "the stats-$f screenshot was not written"
done
plain_h=$(tooltip_height "$SHOT_DIR/stats-plain.png" "$SHOT_DIR/stats-baseline.png" "$sx" "$sy" "$gui_w" 140 80)
shift_h=$(tooltip_height "$SHOT_DIR/stats-shift.png" "$SHOT_DIR/stats-baseline.png" "$sx" "$sy" "$gui_w" 140 80)
echo "spawner tooltip height: plain $plain_h, shift $shift_h (one text line is 10; three is the minimum)"
[ "$plain_h" -gt 0 ] || fail "the spawner item drew no tooltip"
[ "$shift_h" -ge "$((plain_h + 30))" ] \
    || fail "the Shift tooltip is not three text lines taller: plain $plain_h, shift $shift_h"
if [ "$SELFTEST" = stats ]; then
    # The counterfactual: without the stat lines the two boxes are equal. The
    # Shift box was taller, so this inverted expectation must NOT hold.
    echo "FAIL: (selftest: must fail) the Shift tooltip is three lines taller ($shift_h vs $plain_h); the inverted expectation (equal) does not hold" >&2
    exit 1
fi
ctl command "gamerule send_command_feedback true"
ctl close >/dev/null

echo "== NEW: a modifier item's own tooltip names its stat, bounds and hint =="
# SpawnerCategory draws each modifier's stat message and, on hover, the stat's
# description and its declared bounds; the item's own tooltip carries them
# (the modifier is a vanilla item, so the global item_tooltip hook). Sugar
# changes the minimum delay (-10, floor 20): its tooltip is at least two text
# lines taller than a stick's, which is no modifier. Quartz in the offhand
# selects the inverse recipe (+10, ceiling 1600): its bounds are its own and
# the catalyst is kept, so the tooltip grows again.
ctl command "gamemode survival @s"
ctl command "clear @s" || true
ctl command "gamerule send_command_feedback false"
ctl command "item replace entity @s container.27 with minecraft:sugar"
ctl wait 5
ctl open-inventory >/dev/null
ctl wait 3
[ "$(ctl screen | jq -r '.screen')" = inventory ] || fail "open-inventory did not open the inventory"
ui=$(ctl ui)
gui_w=$(jq -r '.gui_size[0] // empty' <<<"$ui")
sx=$(jq -r '[.widgets[] | select(.id == "slot-27")][0].bounds[0] // empty' <<<"$ui")
sy=$(jq -r '[.widgets[] | select(.id == "slot-27")][0].bounds[1] // empty' <<<"$ui")
[ -n "$gui_w" ] && [ -n "$sx" ] && [ -n "$sy" ] || fail "no slot-27 in the inventory ui (gui $gui_w)"
cx=$(awk -v x="$sx" 'BEGIN{print x + 8}')
cy=$(awk -v y="$sy" 'BEGIN{print y + 8}')
# Park the cursor away from every slot, then take the no-tooltip baseline.
ctl click-at 5 5 >/dev/null
ctl wait 3
ctl screenshot "$SHOT_DIR/modifier-baseline.png" >/dev/null
# The tooltip draws for the slot under the cursor and a carried stack hides it:
# click once (pick up) and once more (put back); the cursor stays on the slot.
hover_item() {
    ctl command "item replace entity @s container.27 with $1" >/dev/null
    ctl wait 5
    ctl click-at "$cx" "$cy" >/dev/null
    ctl wait 10
    ctl click-at "$cx" "$cy" >/dev/null
    ctl wait 5
}
hover_item minecraft:sugar
ctl screenshot "$SHOT_DIR/modifier-sugar.png" >/dev/null
hover_item minecraft:stick
ctl screenshot "$SHOT_DIR/modifier-stick.png" >/dev/null
ctl command "item replace entity @s weapon.offhand with minecraft:quartz"
hover_item minecraft:sugar
ctl screenshot "$SHOT_DIR/modifier-sugar-quartz.png" >/dev/null
ctl command "item replace entity @s weapon.offhand with minecraft:air"
for f in baseline sugar stick sugar-quartz; do
    [ -s "$SHOT_DIR/modifier-$f.png" ] || fail "the modifier-$f screenshot was not written"
done
# A multi-line tooltip needs the wider scan margins of the stats phase.
sugar_h=$(tooltip_height "$SHOT_DIR/modifier-sugar.png" "$SHOT_DIR/modifier-baseline.png" "$sx" "$sy" "$gui_w" 140 80)
stick_h=$(tooltip_height "$SHOT_DIR/modifier-stick.png" "$SHOT_DIR/modifier-baseline.png" "$sx" "$sy" "$gui_w" 140 80)
quartz_h=$(tooltip_height "$SHOT_DIR/modifier-sugar-quartz.png" "$SHOT_DIR/modifier-baseline.png" "$sx" "$sy" "$gui_w" 140 80)
echo "modifier tooltip height: sugar $sugar_h, stick $stick_h, sugar+quartz $quartz_h (one text line is 10)"
[ "$stick_h" -gt 0 ] || fail "the stick drew no tooltip"
[ "$sugar_h" -ge "$((stick_h + 20))" ] \
    || fail "the sugar tooltip is not two text lines taller than the stick's: sugar $sugar_h, stick $stick_h"
[ "$quartz_h" -ge "$((sugar_h + 10))" ] \
    || fail "quartz did not add the inverse's lines: sugar $sugar_h, sugar+quartz $quartz_h"
if [ "$SELFTEST" = modifier ]; then
    # The counterfactual: without the modifier lines the tooltips are equal.
    # Sugar's was taller, so this inverted expectation must NOT hold.
    echo "FAIL: (selftest: must fail) the sugar tooltip is two lines taller than the stick's ($sugar_h vs $stick_h); the inverted expectation (equal) does not hold" >&2
    exit 1
fi
ctl command "gamerule send_command_feedback true"
ctl close >/dev/null

echo "== NEW: the config file (ASConfig) =="
# Upstream reads config/apotheosis/apothic_spawners.cfg; the pin binds a mod's
# config files to its own folder, so the file is
# config/apothic_spawners/apothic_spawners.cfg (same keys and format). The file
# written before launch has Spawner Silk Level = 0, where a plain pickaxe
# harvests; the default 1 needs silk touch.
ctl command "gamemode survival @s"
ctl command "kill @e[type=!minecraft:player]"
ctl command "clear @s" || true
ctl command "tp @s 1.5 100 0.5"
ctl wait 4
ctl setblock 0 100 0 apothic_spawners:spawner
ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",delay:2000}"
ctl command "item replace entity @s hotbar.0 with minecraft:diamond_pickaxe"
ctl select 1 >/dev/null
ctl wait 5
before=$(held_damage)
ctl break 0 100 0
ctl wait 20
ctl collect 4
ctl wait 10
after=$(held_damage)
plain=$(count_item apothic_spawners:spawner)
echo "config startup (Spawner Silk Level = 0): plain pickaxe drops $plain, tool damage $((after - before))"
if [ "$SELFTEST" = config ]; then
    # The counterfactual: at the default silk level 1 a plain pickaxe drops
    # nothing. It dropped, so the inverted expectation must NOT hold.
    if [ "$plain" -ge 1 ]; then
        echo "FAIL: (selftest, must fail) the plain pickaxe dropped the spawner at Spawner Silk Level 0; the inverted expectation (nothing) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the silk drop: nothing dropped"
fi
[ "$plain" -ge 1 ] || fail "Spawner Silk Level = 0 did not let a plain pickaxe harvest (drops $plain)"
[ $((after - before)) -eq 1 ] || fail "Spawner Silk Damage = 0 wore the tool $((after - before)), want vanilla's 1"

# The file is re-read at runtime: back to the default silk level 1, the same
# plain break drops nothing.
reload_config 1 0 false 600
ctl command "clear @s" || true
ctl setblock 0 100 0 apothic_spawners:spawner
ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",delay:2000}"
ctl command "item replace entity @s hotbar.0 with minecraft:diamond_pickaxe"
ctl select 1 >/dev/null
ctl wait 5
ctl break 0 100 0
ctl wait 20
ctl collect 4
ctl wait 10
after_reload=$(count_item apothic_spawners:spawner)
echo "config reloaded (Spawner Silk Level = 1): plain pickaxe drops $after_reload"
[ "$after_reload" = "0" ] || fail "the reloaded silk level 1 still let a plain pickaxe harvest (drops $after_reload)"

# Spawner Silk Damage: a silk-touch harvest wears the tool by the configured
# amount (vanilla's own point plus the extra), and 0 leaves only vanilla's.
# WEAR holds the measured wear (the helper's own commands are silenced).
WEAR=0
silk_wear() { # config_damage
    reload_config 1 "$1" false 600
    ctl command "gamemode creative @s" >/dev/null
    silk_pickaxe
    ctl command "gamemode survival @s" >/dev/null
    ctl setblock 0 100 0 apothic_spawners:spawner >/dev/null
    local before after
    before=$(held_damage)
    ctl break 0 100 0 >/dev/null
    ctl wait 10 >/dev/null
    after=$(held_damage)
    WEAR=$((after - before))
}
silk_wear 100
echo "config Spawner Silk Damage = 100: tool damage $WEAR"
[ "$WEAR" -eq 100 ] || fail "the configured silk damage was not applied: worn $WEAR, want 100"
silk_wear 0
echo "config Spawner Silk Damage = 0: tool damage $WEAR"
[ "$WEAR" -eq 1 ] || fail "Spawner Silk Damage = 0 wore the tool $WEAR, want vanilla's 1"

# Spawners Drop Empty: a harvested spawner keeps its contained entity by
# default; with the option on the dropped stack carries no mob and a zero
# countdown (upstream clears nextSpawnData/spawnPotentials and spawnDelay)
# while its stats stay. DROP_DATA is the re-placed block's data.
DROP_DATA=""
drop_probe() {
    ctl command "gamemode creative @s" >/dev/null
    # Only this probe's drop may exist: earlier phases leave plain spawner
    # drops on the ground and in the inventory, and take_item takes the first.
    ctl command "kill @e[type=minecraft:item]" >/dev/null
    ctl command "clear @s" || true
    silk_pickaxe
    ctl command "gamemode survival @s" >/dev/null
    ctl setblock 0 100 0 apothic_spawners:spawner >/dev/null
    ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",min_delay:300,delay:2000}" >/dev/null
    ctl break 0 100 0 >/dev/null
    ctl wait 20 >/dev/null
    ctl collect 8 >/dev/null
    ctl wait 10 >/dev/null
    take_item apothic_spawners:spawner >/dev/null
    ctl command "tp @s 4.5 100 3.5" >/dev/null
    ctl wait 4 >/dev/null
    ctl setblock 4 100 0 minecraft:air >/dev/null
    # The place checks the client's block view: give the setblock a tick to reach it.
    ctl wait 4 >/dev/null
    # Not silenced: a refused placement must show its reply in the log.
    ctl place 4 100 0
    ctl wait 10 >/dev/null
    DROP_DATA=$(block_data 4 100 0)
}
ctl command "clear @s" || true
reload_config 1 0 false 600
drop_probe
kept=$DROP_DATA
echo "Spawners Drop Empty = false, re-placed: $kept"
echo "$kept" | grep -q 'mob: "minecraft:zombie"' || fail "the default drop lost its mob: $kept"
echo "$kept" | grep -q 'min_delay: 300' || fail "the default drop lost its stats: $kept"
reload_config 1 0 true 600
drop_probe
emptied=$DROP_DATA
echo "Spawners Drop Empty = true, re-placed: $emptied"
if echo "$emptied" | grep -q 'mob:'; then
    fail "the empty drop kept a contained entity: $emptied"
fi
echo "$emptied" | grep -q 'delay: 0' || fail "the empty drop kept a countdown: $emptied"
echo "$emptied" | grep -q 'min_delay: 300' || fail "the empty drop lost its stats: $emptied"
ctl setblock 4 100 0 minecraft:air

# Entity Despawn Delay: a spawner-spawned mob is kept while the delay has not
# elapsed; a mob summoned another way is not. Past 128 blocks vanilla's
# far-away discard is deterministic, and the player stays within simulation
# distance so the mob keeps ticking.
reload_config 1 0 false 600
ctl command "gamemode creative @s"
ctl command "kill @e[type=!minecraft:player]"
ctl wait 10
# The mob's chunk must tick while the player is away (>128 blocks): every
# chunk around the spawner is force-loaded so the mob ticks wherever it
# spawned (one chunk was not enough: a mob in the neighbouring one never ran
# its despawn check, runs 50731675895/50736088582).
ctl command "forceload add -16 -16 16 16"
# By this phase the e2e clock has drifted into daylight; vanilla's monster
# light rule (now enforced unless ignore_light/ignore_conditions is set)
# correctly refuses a zombie spawn under noon sky, so set the time back to
# midnight for this pre-existing despawn probe.
ctl command "time set midnight"
ctl fill 134 99 -6 146 99 6 minecraft:stone
ctl setblock 0 100 0 apothic_spawners:spawner
# spawn_count 4: each spawn attempt may draw a target whose two block spaces
# are occupied by the floor, so one attempt can miss; four make a miss rare.
ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",delay:1,no_ai:1b,ignore_light:1b,spawn_count:4,max_nearby:1}"
ctl command "tp @s 0.5 100 3.5"
ctl wait 40
ctl command "data merge block 0 100 0 {delay:2000}"
tagged() { entity_exists '@e[type=minecraft:zombie,tag=apothic_spawners.spawner_spawned,limit=1]'; }
control() { entity_exists '@e[type=minecraft:zombie,tag=!apothic_spawners.spawner_spawned,limit=1]'; }
for attempt in 1 2 3; do
    if tagged; then break; fi
    echo "no tagged zombie after attempt $((attempt - 1)); rearming the spawner"
    ctl command "data merge block 0 100 0 {delay:1}" >/dev/null
    ctl wait 40
    ctl command "data merge block 0 100 0 {delay:2000}" >/dev/null
done
echo "spawner delay after the spawn attempts: $(block_value 0 100 0 delay)"
tagged && echo "the spawner-spawned zombie exists" || fail "the spawner spawned no tagged zombie"
ctl command "tp @s 140 100 0.5"
ctl wait 20
if tagged; then tagged_now=yes; else tagged_now=no; fi
echo "spawner-spawned zombie 20 ticks after the player left (delay 600): $tagged_now"
[ "$tagged_now" = yes ] || fail "the spawner-spawned mob despawned despite Entity Despawn Delay 600"
ctl command "summon minecraft:zombie 2 100 0 {NoAI:1b}"
ctl wait 20
if control; then control_now=yes; else control_now=no; fi
echo "summoned control zombie at the same distance: $control_now"
[ "$control_now" = no ] || fail "the summoned zombie did not despawn (the distance test is not decisive)"
reload_config 1 0 false 0
# The config is polled once a second and the despawn check runs per tick: a
# fixed wait raced the reload once (run 50731675895 kept the mob after 30
# ticks), so the release is waited for with a bound and the wait printed.
tagged_now=yes
waited=0
while [ "$waited" -lt 200 ]; do
    ctl wait 20
    waited=$((waited + 20))
    if ! tagged; then tagged_now=no; break; fi
done
echo "spawner-spawned zombie after Entity Despawn Delay = 0: $tagged_now (waited $waited ticks)"
[ "$tagged_now" = no ] || fail "Entity Despawn Delay = 0 still kept the mob"
ctl command "forceload remove -16 -16 16 16"

echo "== NEW: echoing re-rolls a spawner mob's loot and multiplies its experience =="
# ASEvents.handleEchoing / handleEchoingXp: the spawner stamps its echoing level
# on the mobs it made; at their death the loot table is rolled once more per
# level and the dropped experience is multiplied by 1 + level. A cow's table
# rolls 1-3 beef, so echoing 3 (four rolls) gives at least 4 where one roll
# gives at most 3; its 1-3 experience becomes 4-12.
reload_config 1 0 false 600
ctl command "gamemode creative @s"
ctl command "kill @e[type=!minecraft:player]"
ctl command "clear @s" || true
ctl fill -16 99 -16 16 99 16 minecraft:stone
ctl fill -16 100 -16 16 106 16 minecraft:air
ctl tp 0.5 100 3.5
ctl wait 10
beef_on_ground() { ctl entities 32 minecraft:item | jq '[.entities[] | select(.item.item == "minecraft:beef") | .item.count] | add // 0'; }
xp_on_ground() { ctl entities 32 minecraft:experience_orb | jq '[.entities[] | .value] | add // 0'; }
# One kill, then the drops and orbs it left on the ground (KILL_BEEF/KILL_XP):
# the previous kill's items are cleared first, and the player stands outside
# the orbs' 8-block attraction so nothing is picked up.
measure_kill() { # selector
    ctl command "kill @e[type=minecraft:item]" >/dev/null
    ctl command "kill @e[type=minecraft:experience_orb]" >/dev/null
    ctl wait 5
    ctl command "damage $1 1000 minecraft:player_attack by @s from @s"
    ctl wait 10
    KILL_BEEF=$(beef_on_ground)
    KILL_XP=$(xp_on_ground)
    echo "$1 killed: beef $KILL_BEEF, xp $KILL_XP"
}
# A spawner with echoing 3 makes one cow (no AI keeps it by the spawner). It
# sits one block above the floor and spawns four attempts a due tick, as the
# despawn phase does: a single attempt that draws the spawner's own position
# costs a full 200-800 tick redraw.
ctl setblock 0 101 0 apothic_spawners:spawner
ctl command "data merge block 0 101 0 {mob:\"minecraft:cow\",delay:1,spawn_count:4,max_nearby:1,spawn_range:1,no_ai:1b,echoing:3}"
cows=0
for _ in 1 2 3 4 5; do
    ctl wait 20
    cows=$(ctl entities 32 minecraft:cow | jq -r '.entities | length')
    [ "$cows" -ge 1 ] && break
done
ctl command "data merge block 0 101 0 {delay:2000}"
echo "spawned cows: $cows"
[ "$cows" -ge 1 ] || fail "the echoing spawner spawned no cow"
if entity_exists '@e[type=minecraft:cow,tag=apothic_spawners.echoing.3,limit=1]'; then stamped=yes; else stamped=no; fi
echo "the spawned cow carries the echoing tag: $stamped"
[ "$stamped" = yes ] || fail "the spawned cow does not carry apothic_spawners.echoing.3"
ctl tp 12.5 100 0.5
ctl wait 5
measure_kill '@e[type=minecraft:cow,limit=1]'
echo_beef=$KILL_BEEF
echo_xp=$KILL_XP
# The differential: an ordinary cow, the same kill, one loot roll. The echoing
# spawner made several cows in its first due tick (the nearby count is read
# before the tick's earlier spawns are visible), so every cow is cleared first
# and the summoned one is the only cow. A killed mob stays in the entity list
# through its death animation, so the clear is waited for.
ctl command "kill @e[type=minecraft:cow]"
left=1
for _ in 1 2 3 4; do
    ctl wait 10
    left=$(ctl entities 32 minecraft:cow | jq -r '.entities | length')
    [ "$left" = 0 ] && break
done
echo "echoing cows left after the clear: $left"
[ "$left" = 0 ] || fail "the echoing cows did not clear: $left left"
ctl command "summon minecraft:cow 4 100 0 {NoAI:1b}"
ctl wait 5
plain_cows=$(ctl entities 32 minecraft:cow | jq -r '.entities | length')
echo "cows before the control kill: $plain_cows"
[ "$plain_cows" = 1 ] || fail "the control cow is not the only cow: $plain_cows"
ctl tp 16.5 100 0.5
ctl wait 5
measure_kill '@e[type=minecraft:cow,limit=1]'
plain_beef=$KILL_BEEF
plain_xp=$KILL_XP
if [ "$SELFTEST" = echoing ]; then
    # The inversion: echoing is expected to make no difference. It did, so
    # this run must fail.
    if [ "$echo_beef" -ge 4 ] && [ "$echo_xp" -ge 4 ]; then
        echo "FAIL: (selftest, must fail) the echoing cow dropped $echo_beef beef and $echo_xp xp; the inverted expectation (the plain amounts) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the echoing drops: beef $echo_beef, xp $echo_xp"
fi
[ "$echo_beef" -ge 4 ] || fail "the echoing cow dropped $echo_beef beef, expected at least 4 (each roll is 1-3)"
[ "$echo_xp" -ge 4 ] || fail "the echoing cow dropped $echo_xp experience, expected at least 4"
[ "$plain_beef" -ge 1 ] || fail "the plain cow dropped no beef (the control kill is not a player kill?)"
[ "$plain_beef" -le 3 ] || fail "the plain cow dropped $plain_beef beef, expected at most 3"
[ "$plain_xp" -le 3 ] || fail "the plain cow dropped $plain_xp experience, expected at most 3"
ctl tp 4 100 2.5
ctl wait 4
ctl look-at block 0 101 0
ctl screenshot "$SHOT_DIR/echoing-drops.png"
[ -s "$SHOT_DIR/echoing-drops.png" ] || fail "the echoing-drops screenshot was not written"

echo "== NEW: the no-AI movable mob (the flag, refused teleports, split children) =="
# ASEvents.tickDumbMobs / dumbMobsCantTeleport / split: a spawner stamps
# apotheosis.movable on the no-AI mobs it makes; a movable mob refuses
# teleports (its own ender teleport, /tp); and a split passes the flag to the
# children. The travel half (a no-AI mob moving on its own input) needs a read
# of the mob's move input or a travel call, which the pin has no surface for:
# it is recorded as a gap, not faked.
reload_config 1 0 false 600
ctl command "gamemode creative @s"
ctl command "kill @e[type=!minecraft:player]"
ctl command "clear @s" || true
ctl fill -16 99 -16 16 99 16 minecraft:stone
ctl fill -16 100 -16 16 106 16 minecraft:air
ctl tp 0.5 100 3.5
ctl wait 10

# 1. The spawner stamps the flag on the no-AI mob it makes.
ctl command "time set midnight"
ctl setblock 0 101 0 apothic_spawners:spawner
ctl command "data merge block 0 101 0 {mob:\"minecraft:zombie\",delay:1,no_ai:1b,ignore_light:1b,spawn_count:4,max_nearby:1,spawn_range:1}"
stamped=""
for stamp_attempt in 1 2 3 4; do
    ctl wait 60
    ctl command "data merge block 0 101 0 {delay:2000}"
    stamped=$(entity_value '@e[type=minecraft:zombie,tag=apothic_spawners.spawner_spawned,limit=1]' Tags)
    echo "$stamped" | grep -q 'apothic_spawners.spawner_spawned' && break
    echo "no spawner zombie after stamp attempt $stamp_attempt; re-arming the spawner"
    ctl command "data merge block 0 101 0 {delay:1}"
done
echo "spawner-spawned zombie tags: ${stamped:-none}"
echo "$stamped" | grep -q 'apotheosis.movable' || fail "the spawner's no-AI mob is not stamped movable: ${stamped:-none}"

# 2. A no-AI movable enderman refuses its own teleport; a plain no-AI one
# teleports away. Each enderman is sealed in its own 1x1x4 glass shaft (open
# top), so walking out is impossible: only a teleport can leave it. Both are
# NoAI: the hurt teleport runs with or without AI (Enderman.hurtServer), and a
# no-AI mob cannot wander, so the only way out is the teleport under test. The
# player stands far off. Without an attacker a hurt enderman has a 9-in-10
# chance to try a teleport (Enderman.teleport_chance), so ten hits make the
# control leave for certain.
ctl command "kill @e[type=!minecraft:player]"
ctl wait 10
ctl tp 0.5 100 40.5
ctl wait 4
ctl fill -6 100 -2 -2 104 2 minecraft:glass
ctl fill -4 100 0 -4 103 0 minecraft:air
ctl fill 2 100 -2 6 104 2 minecraft:glass
ctl fill 4 100 0 4 103 0 minecraft:air
ctl command "summon minecraft:enderman -4 100 0 {NoAI:1b,Tags:[\"apotheosis.movable\"]}"
ctl command "summon minecraft:enderman 4 100 0 {NoAI:1b}"
ctl wait 10
for _ in 1 2 3 4 5 6 7 8 9 10; do
    ctl command "damage @e[type=minecraft:enderman,tag=apotheosis.movable,limit=1] 1 minecraft:generic"
    ctl command "damage @e[type=minecraft:enderman,tag=!apotheosis.movable,limit=1] 1 minecraft:generic"
    ctl wait 5
done
# A teleport lands at random up to 32 blocks away: the control may land near
# its start by chance, so it is hit again (bounded) until it is clearly gone.
# Containment is horizontal: a sphere around the shaft's floor also reads "no"
# when the mob merely jumps (its feet rise past the radius), which failed a run
# with the enderman still inside. Pos is read from the entity data.
in_shaft() { # selector cx cz -> yes/no
    local pos x z
    pos=$(entity_value "$1" Pos)
    x=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f1)
    z=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f3)
    awk -v x="$x" -v z="$z" -v cx="$2" -v cz="$3" 'BEGIN { exit !((x-cx)^2 + (z-cz)^2 <= 1.0) }' && echo yes || echo no
}
for attempt in 1 2 3 4 5; do
    kept=$(in_shaft '@e[type=minecraft:enderman,tag=apotheosis.movable,limit=1]' -4 0)
    moved=$(in_shaft '@e[type=minecraft:enderman,tag=!apotheosis.movable,limit=1]' 4 0)
    [ "$moved" = no ] && break
    echo "control enderman still in its shaft (attempt $attempt): hitting it again"
    ctl command "damage @e[type=minecraft:enderman,tag=!apotheosis.movable,limit=1] 1 minecraft:generic"
    ctl wait 5
done
echo "movable enderman horizontally within its shaft: $kept (want yes)"
echo "control enderman horizontally within its shaft: $moved (want no)"
if [ "$SELFTEST" = movable ]; then
    # The inversion: the movable enderman is expected to have teleported. It
    # was kept, so this run must fail.
    if [ "$kept" = yes ]; then
        echo "FAIL: (selftest, must fail) the movable enderman stayed in its shaft; the inverted expectation (teleported) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the movable rule: the enderman teleported anyway"
fi
[ "$kept" = yes ] || fail "the movable enderman teleported out of its shaft despite the flag"
[ "$moved" = no ] || fail "the control enderman did not teleport out of its shaft (the teleport trigger is not decisive)"
ctl tp 0.5 100 2.5
ctl wait 4
ctl look-at -4 100 0
ctl wait 10
ctl screenshot "$SHOT_DIR/movable-enderman.png"
[ -s "$SHOT_DIR/movable-enderman.png" ] || fail "the movable-enderman screenshot was not written"
ctl command "kill @e[type=minecraft:enderman]"

# 3. /tp and /teleport: the teleport_command hook refuses only a no-AI mob
#    carrying the movable flag (the rule is scoped to the no-AI mobs the
#    spawner marks). A tagged AI zombie, a tagged armor stand (not a mob) and
#    a tagged player all move; a tagged no-AI zombie stays; an untagged no-AI
#    control moves, so the flag - not the frozen AI - is what refuses it.
#    Positions are read exactly (Pos from the entity data), not with a sphere
#    check: a mob's feet move as it stands, and the near() chat read was
#    fragile.
horiz_near() { # "[x, y, z]" cx cz -> yes/no on the horizontal distance <= 1
    local pos=$1 x z
    x=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f1)
    z=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f3)
    awk -v x="$x" -v z="$z" -v cx="$2" -v cz="$3" 'BEGIN { exit !((x-cx)^2 + (z-cz)^2 <= 1.0) }' && echo yes || echo no
}
ctl command "kill @e[type=!minecraft:player]"
ctl wait 10
ctl tp 0.5 100 3.5
ctl wait 5
ctl command "summon minecraft:zombie -8 100 6 {NoAI:1b,Tags:[\"apotheosis.movable\",\"probe.noai\"]}"
ctl command "summon minecraft:zombie 0 100 6 {NoAI:0b,Tags:[\"apotheosis.movable\",\"probe.ai\"]}"
ctl command "summon minecraft:zombie 8 100 6 {NoAI:1b,Tags:[\"probe.plain\"]}"
ctl command "summon minecraft:armor_stand -12 100 6 {Tags:[\"apotheosis.movable\"]}"
ctl command "summon minecraft:armor_stand 12 100 6"
ctl wait 10
ctl command "tp @e[type=minecraft:zombie,tag=probe.noai,limit=1] -8 100 14"
ctl command "tp @e[type=minecraft:zombie,tag=probe.ai,limit=1] 0 100 14"
ctl command "tp @e[type=minecraft:zombie,tag=probe.plain,limit=1] 8 100 14"
ctl command "tp @e[type=minecraft:armor_stand,tag=apotheosis.movable,limit=1] -12 100 14"
ctl command "tp @e[type=minecraft:armor_stand,tag=!apotheosis.movable,limit=1] 12 100 14"
ctl wait 5
noai_pos=$(entity_value '@e[type=minecraft:zombie,tag=probe.noai,limit=1]' Pos)
ai_pos=$(entity_value '@e[type=minecraft:zombie,tag=probe.ai,limit=1]' Pos)
plain_pos=$(entity_value '@e[type=minecraft:zombie,tag=probe.plain,limit=1]' Pos)
stand_pos=$(entity_value '@e[type=minecraft:armor_stand,tag=apotheosis.movable,limit=1]' Pos)
control_pos=$(entity_value '@e[type=minecraft:armor_stand,tag=!apotheosis.movable,limit=1]' Pos)
# The AI zombie walks after its tp (a wander of 2-3 blocks in a few ticks is
# normal), so its read compares the distance to the target (0, 14) against
# the distance to its start (0, 6): refused it stays nearer its start, moved
# it stays nearer the target.
closer_to() { # "[x, y, z]" tx tz sx sz -> yes when nearer (tx,tz) than (sx,sz)
    local pos=$1 x z
    x=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f1)
    z=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f3)
    awk -v x="$x" -v z="$z" -v tx="$2" -v tz="$3" -v sx="$4" -v sz="$5" \
        'BEGIN { exit !((x-tx)^2 + (z-tz)^2 < (x-sx)^2 + (z-sz)^2) }' && echo yes || echo no
}
noai_kept=$(horiz_near "$noai_pos" -8 6)
ai_moved=$(closer_to "$ai_pos" 0 14 0 6)
plain_moved=$(horiz_near "$plain_pos" 8 14)
stand_moved=$(horiz_near "$stand_pos" -12 14)
control_moved=$(horiz_near "$control_pos" 12 14)
# The player probe: the flag is added, the command teleports @s, and the
# client state's position decides moved vs refused (distance from 6 100 3.5).
# A player is not a mob, so the scoped rule leaves it alone.
ctl command "tag @s add apotheosis.movable"
ctl wait 4
ctl command "tp @s 6 100 3.5"
ctl wait 5
player_dist=$(ctl state | jq -r '(.player.position) as $p | (($p[0]-6)*($p[0]-6) + ($p[1]-100)*($p[1]-100) + ($p[2]-3.5)*($p[2]-3.5)) | sqrt | floor')
ctl command "tag @s remove apotheosis.movable"
if [ "$player_dist" -le 1 ]; then player_moved=yes; else player_moved=no; fi
echo "tp probe flagged no-AI zombie kept: $noai_kept (pos $noai_pos; want yes)"
echo "tp probe flagged AI zombie moved: $ai_moved (pos $ai_pos; want yes)"
echo "tp probe no-AI control zombie moved: $plain_moved (pos $plain_pos; want yes)"
echo "tp probe flagged stand moved: $stand_moved (pos $stand_pos; want yes)"
echo "tp probe control stand moved: $control_moved (pos $control_pos; want yes)"
echo "tp probe flagged player moved: $player_moved (distance $player_dist; want yes)"
[ "$control_moved" = yes ] || fail "the control armor stand was not moved by /tp (the command did not run)"
[ "$stand_moved" = yes ] || fail "the tagged armor stand (not a mob) was refused by /tp"
[ "$plain_moved" = yes ] || fail "the untagged no-AI zombie was refused by /tp (the flag is not required)"
[ "$noai_kept" = yes ] || fail "the tagged no-AI zombie was moved by /tp"
[ "$player_moved" = yes ] || fail "the tagged player (not a mob) was refused by /tp"
if [ "$SELFTEST" = tp-scope ]; then
    # The scoping's inversion: the tagged AI zombie is expected to be
    # refused. It moved, so this run must fail.
    if [ "$ai_moved" = yes ]; then
        echo "FAIL: (selftest, must fail) the tagged AI zombie moved by /tp; the inverted expectation (refused) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the scoping: the AI zombie was refused"
fi
[ "$ai_moved" = yes ] || fail "the tagged AI zombie was refused by /tp (the refusal is not scoped to no-AI mobs)"
if [ "$SELFTEST" = tp ]; then
    # The no-AI refusal's inversion: it is expected to have moved. It was
    # kept, so this run must fail.
    if [ "$noai_kept" = yes ]; then
        echo "FAIL: (selftest, must fail) the tagged no-AI zombie was kept by /tp; the inverted expectation (moved) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the no-AI refusal: the zombie moved anyway"
fi
ctl command "kill @e[type=minecraft:armor_stand]"
ctl command "kill @e[type=minecraft:zombie]"

# 4. A split passes the flag to the children. The pin's mob_split event
# exposes no child handle, so the parent's split is recorded and each child is
# stamped as it joins.
ctl command "kill @e[type=!minecraft:player]"
ctl wait 20
ctl command "summon minecraft:slime 0 100 5 {Size:4,NoAI:1b,Tags:[\"apotheosis.movable\"]}"
ctl wait 10
ctl command "damage @e[type=minecraft:slime,limit=1] 1000 minecraft:player_attack by @s from @s"
ctl wait 20
children=$(ctl entities 32 minecraft:slime | jq -r '.entities | length')
echo "slimes after the split: $children"
[ "$children" -ge 2 ] || fail "the slime did not split ($children slimes)"
entity_exists '@e[type=minecraft:slime,tag=apotheosis.movable,limit=1]' || fail "no split child carries the movable flag"
if entity_exists '@e[type=minecraft:slime,tag=!apotheosis.movable,limit=1]'; then
    fail "a slime without the movable flag exists after the split"
fi

# 5. /spreadplayers: the spread_players_teleport hook refuses a no-AI movable
#    mob like /tp's does. The pin dispatches it once per target after the spot
#    is drawn; a cancel leaves the entity where it is. A stone platform keeps
#    the entities and the camera off the terrain, and the tagged zombie is
#    NoAI: its x/z never move on their own. The flagged zombie starts outside
#    the spread's square (maxRange 10 around 40 0), so "still at its start"
#    can only mean the teleport was refused; the control must prove the
#    command ran, because 32 0 is already inside the square when nothing
#    happens.
ctl command "kill @e[type=!minecraft:player]"
ctl wait 20
ctl fill 24 99 -12 52 99 12 minecraft:stone
ctl fill 24 100 -12 52 106 12 minecraft:air
ctl tp 0.5 100 3.5
ctl wait 4
ctl command "summon minecraft:zombie 28 100 0 {NoAI:1b,Tags:[\"apotheosis.movable\",\"probe.spread\"]}"
ctl command "summon minecraft:armor_stand 32 100 0 {Tags:[\"probe.spread\"]}"
ctl wait 10
spread_in_box() { # "[x, y, z]" cx cz range -> yes/no on both horizontal axes
    local pos=$1 x z
    x=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f1)
    z=$(printf '%s' "$pos" | sed 's/[][]//g; s/d//g' | cut -d, -f3)
    awk -v x="$x" -v z="$z" -v cx="$2" -v cz="$3" -v r="$4" \
        'BEGIN { exit !(x-cx <= r && cx-x <= r && z-cz <= r && cz-z <= r) }' && echo yes || echo no
}
spread_left_start() { # "[x, y, z]" sx sz -> yes/no when more than 1 away from the start
    if [ "$(horiz_near "$1" "$2" "$3")" = yes ]; then echo no; else echo yes; fi
}
ctl command "spreadplayers 40 0 1 10 false @e[tag=probe.spread]"
ctl wait 10
spread_pos=$(entity_value '@e[type=minecraft:zombie,tag=apotheosis.movable,limit=1]' Pos)
spread_control_pos=$(entity_value '@e[type=minecraft:armor_stand,tag=probe.spread,limit=1]' Pos)
# A control can land within a block of its old spot by chance (~1 %): spread
# again (bounded) rather than call that a failure.
for attempt in 1 2 3 4; do
    spread_kept=$(horiz_near "$spread_pos" 28 0)
    # maxRange 10 around 40, 0 in block centres: a spread to the block at
    # x = 50 lands at 50.5, so the box allows the half-block centre offset.
    spread_control_in=$(spread_in_box "$spread_control_pos" 40 0 10.5)
    spread_control_moved=$(spread_left_start "$spread_control_pos" 32 0)
    [ "$spread_control_moved" = yes ] && break
    echo "control stand landed on its old spot (attempt $attempt): spreading again"
    ctl command "spreadplayers 40 0 1 10 false @e[tag=probe.spread]"
    ctl wait 10
    spread_pos=$(entity_value '@e[type=minecraft:zombie,tag=apotheosis.movable,limit=1]' Pos)
    spread_control_pos=$(entity_value '@e[type=minecraft:armor_stand,tag=probe.spread,limit=1]' Pos)
done
echo "spreadplayers probe flagged zombie kept: $spread_kept (pos $spread_pos; want yes)"
echo "spreadplayers probe control in the maxRange square: $spread_control_in (pos $spread_control_pos; want yes)"
echo "spreadplayers probe control left its start: $spread_control_moved (want yes)"
[ "$spread_control_in" = yes ] || fail "the control armor stand is outside the spread's maxRange square"
[ "$spread_control_moved" = yes ] || fail "the control armor stand was not moved by /spreadplayers (the command did not run, or the hook refused the unflagged stand)"
if [ "$SELFTEST" = spread ]; then
    # The inversion: the flagged zombie is expected to have been spread. It
    # was kept, so this run must fail.
    if [ "$spread_kept" = yes ]; then
        echo "FAIL: (selftest, must fail) the movable zombie was kept by /spreadplayers; the inverted expectation (spread) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the spread rule: the zombie was spread anyway"
fi
[ "$spread_kept" = yes ] || fail "the movable zombie was moved by /spreadplayers"
ctl tp 28 100 10
ctl wait 4
ctl look-at 28 100 0
ctl wait 4
ctl screenshot "$SHOT_DIR/spreadplayers-probe.png"
[ -s "$SHOT_DIR/spreadplayers-probe.png" ] || fail "the spreadplayers screenshot was not written"

# 6. ignore_conditions / ignore_light: the monster spawn light rule
#    (ApothSpawnerTile.checkSpawnPositionSpawner / checkSpawnRules). At noon on
#    a bedrock floor under open sky a zombie fails Monster.isDarkEnoughToSpawn
#    (sky light 15), so a spawner with both flags off spawns none; setting
#    ignore_light:1b bypasses the light check alone and ignore_conditions:1b
#    bypasses every condition. The screenshots are the same daylight camera
#    before and after the flagged spawn, so the pixel differential proves the
#    zombie is visible in the frame.
ctl command "gamerule send_command_feedback false"
ctl command "kill @e[type=!minecraft:player]"
ctl command "time set 6000"
ctl fill -8 99 -8 8 99 8 minecraft:bedrock
ctl fill -8 100 -8 8 106 8 minecraft:air
ctl tp 0.5 100 4.5
ctl wait 10
ctl look-at 0 100 0
ctl setblock 0 100 0 apothic_spawners:spawner
ctl command "data merge block 0 100 0 {mob:\"minecraft:zombie\",min_delay:20,max_delay:21,delay:1,spawn_count:2,max_nearby:32,player_range:100,spawn_range:0,ignore_conditions:0b,ignore_light:0b,redstone_control:0b}"
ctl wait 140
unflagged=$(zombies)
echo "daylight zombie spawns with both ignore flags off: $unflagged (want 0)"
ctl screenshot "$SHOT_DIR/ignore-light-baseline.png"
[ -s "$SHOT_DIR/ignore-light-baseline.png" ] || fail "the ignore-light baseline screenshot was not written"
[ "$unflagged" -eq 0 ] || fail "a zombie spawned in daylight with both ignore flags off ($unflagged)"

ctl command "data merge block 0 100 0 {ignore_light:1b,delay:1}"
ctl wait 140
flagged=$(zombies)
echo "daylight zombie spawns with ignore_light:1b: $flagged (want >= 1)"
ctl screenshot "$SHOT_DIR/ignore-light-flagged.png"
[ -s "$SHOT_DIR/ignore-light-flagged.png" ] || fail "the ignore-light flagged screenshot was not written"
light_px=$(pixel_diff "$SHOT_DIR/ignore-light-flagged.png" "$SHOT_DIR/ignore-light-baseline.png" 0.25 0.25 0.75 0.75)
echo "ignore-light pixels differing (flagged vs baseline): $light_px (min 80)"
if [ "$SELFTEST" = ignore ] || [ "$SELFTEST" = 1 ]; then
    if [ "$flagged" -ge 1 ]; then
        marker='(selftest: must fail)'
        [ "$SELFTEST" = 1 ] && marker='(selftest, must fail)'
        echo "FAIL: $marker the flagged daylight spawner spawned $flagged zombies; the inverted expectation (none) does not hold" >&2
        exit 1
    fi
    fail "SELFTEST=$SELFTEST could not invert the ignore_light spawn: nothing spawned"
fi
[ "$flagged" -ge 1 ] || fail "ignore_light:1b did not bypass the daylight light rule"
[ "$light_px" -ge 80 ] || fail "the flagged zombie was not visible in the frame ($light_px px)"

ctl command "kill @e[type=minecraft:zombie]"
ctl wait 20
ctl command "data merge block 0 100 0 {ignore_light:0b,ignore_conditions:1b,delay:1}"
ctl wait 140
conditions=$(zombies)
echo "daylight zombie spawns with ignore_conditions:1b: $conditions (want >= 1)"
[ "$conditions" -ge 1 ] || fail "ignore_conditions:1b did not bypass the daylight light rule"
ctl command "gamerule send_command_feedback true"
ctl command "time set midnight"

echo "PASS: Apothic Spawners e2e (counterfactual=$COUNTERFACTUAL selftest=$SELFTEST)"
