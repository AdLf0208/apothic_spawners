//! Game-side glue for Apothic Spawners: the spawner block entity's stats,
//! countdown and spawn loop, the modifier items, the spawn-egg interaction, the
//! vanilla-spawner bridge and the silk-touch drop.
//!
//! Re-cut from the retired `.hnmod` bundle at pin `7ec3f5b` (SDK-v2): the old
//! per-hook helper files are now Parts on the spawner block and its block entity
//! type, plus two global hooks (`block_drops`, `explosion_detonate`) and the
//! `level_tick_post` that finishes an armed detonation.
//!
//! Upstream replaces vanilla's spawner block entity and item. Horizon content
//! mods cannot replace a vanilla block, so this port adds
//! `apothic_spawners:spawner` and bridges a vanilla spawner (silk-touch drop,
//! in-place conversion).

use std::sync::Mutex;

use mod_api::LightLayer;
use mod_api::{BlockDropsEvent, BlockEntityEvent, BlockEntityPart, BlockEntitySubmitEvent};
use mod_api::{BlockEntityTickEvent, BlockEntityTickReply, BlockEntityTicksEvent};
use mod_api::{
    BlockEntityUpdateTagEvent, BlockPart, BlockUpdateFlags, ClientHost, Compound, Config,
};
use mod_api::{ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Despawn, EnchantmentEffect};
use mod_api::{EnderEntityTeleportEvent, EntityJoinLevelEvent, EntityTickListenedEvent};
use mod_api::{EntityTickPreEvent, EquipmentSlot, ExplosionDetonateEvent, ExplosionInteraction};
use mod_api::{ExplosionSettings, FinalizeSpawnEvent, Flow, Hand, Host, HostSide, HostTransaction};
use mod_api::{Identifier, InteractionResult, ItemDisplayContext, ItemDrop, ItemPart, ItemPlace};
use mod_api::{ItemResource, ItemStack, ItemTooltipEvent, LevelHost, LevelRef, LevelSide};
use mod_api::{LivingDropsEvent, LivingExperienceDropEvent, LoopContext, LootDropsEvent};
use mod_api::{MobDespawnEvent, MobSplitEvent, OnBlockPlacedByEvent, OnDestroyedByPlayerEvent};
use mod_api::{RandomSource, RegisterConfigsEvent, Registrar, ServerHost, SpawnReason};
use mod_api::{SpreadPlayersTeleportEvent, Tag, TeleportCommandEvent, Text, UseItemOnEvent};

use crate::runtime::{ARMED, ASConfig, CONFIG_FILE, DEFAULT_CONFIG_TEXT, DEFAULT_MAX_DELAY};
use crate::runtime::{DEFAULT_MAX_NEARBY, DEFAULT_MIN_DELAY, DEFAULT_PLAYER_RANGE};
use crate::runtime::{DEFAULT_SPAWN_COUNT, DEFAULT_SPAWN_RANGE, MOD_ID, MOVABLE_TAG, PendingSplit};
use crate::runtime::{SPAWNER_SPAWNED_TAG, STABLE, Stats, activated, apply, banned, change_for};
use crate::runtime::{claims_split_child, dark_enough, despawn_denied, display_egg};
use crate::runtime::{echoed_experience, echoing_level, echoing_rolls, echoing_tag};
use crate::runtime::{extra_silk_damage, is_light_rule_monster, passes_spawn_conditions};
use crate::runtime::{harvests_spawner, health_for, in_spawn_area, movable, next_delay};
use crate::runtime::{parse_config, refuses_teleport, silk_damage, spin_degrees_per_tick};
use crate::runtime::{spin_delay, spin_phase, split_propagates};

/// Our block and item (`ApothicBlocks.SPAWNER` / `ApothicItems.SPAWNER`).
pub(crate) const SPAWNER: &str = "apothic_spawners:spawner";
/// The vanilla block the port bridges to.
pub(crate) const VANILLA_SPAWNER: &str = "minecraft:spawner";

/// The block entity's own keys, kept apart from the stats so `/data get` and a
/// dropped item read them plainly.
const MOB: &str = "mob";
const DELAY: &str = "delay";
/// The instability countdown (`ApothSpawnerTile.unstableTicks`): absent or -1
/// when stable, 0..=60 counting, -2 armed for the detonation.
const UNSTABLE: &str = "unstable_ticks";

/// `ApothSpawnerTile`'s detonation numbers.
const UNSTABLE_MOB_COUNT: usize = 12;
const INSTABILITY_RADIUS: f32 = 8.0;
const LOOT_SCATTER_RADIUS: f64 = 2.0;
/// The loot table `ASObjects.UNSTABLE_SPAWNER_LOOT` names.
const UNSTABLE_LOOT: &str = "apothic_spawners:gameplay/unstable_spawner";

/// The capturing enchantment (`ASObjects.CAPTURING_ENCH`): the id of the
/// carried definition, whose `effects` map declares the effect key below.
const CAPTURING: &str = "apothic_spawners:capturing";
/// The entity type tag a captured kill skips (`ASObjects.BLACKLISTED_FROM_SPAWNERS`),
/// carried from the mod's own data.
const BLACKLISTED_FROM_SPAWNERS: &str = "apothic_spawners:blacklisted_from_spawners";

/// Detonations armed by a block entity tick, finished at `level_tick_post`:
/// the ticking entity is out of the world and must not be removed under its
/// own tick's borrow. Keyed by dimension id and position.
static ARMED_SPAWNERS: Mutex<Vec<(String, [i32; 3])>> = Mutex::new(Vec::new());

/// The mobs whose teleports the `ender_entity_teleport` hook serves and must
/// refuse, by entity id: that hook is handed no game host, so it cannot read
/// tags or no-AI state; `entity_tick_pre` refreshes this before they tick.
static DUMB_ENTITIES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Splits whose children have not all joined yet: `mob_split` records the
/// parent, and each child's join is stamped from the record (the event
/// exposes no handle to the children themselves).
static PENDING_SPLITS: Mutex<Vec<PendingSplit>> = Mutex::new(Vec::new());

/// What a cube mob's last tick showed: whether it was a no-AI movable one and
/// where it stood. A splitting parent has already left the level when
/// `mob_split` runs (`AbstractCubeMob.remove` splits after the body is gone),
/// so the split rule reads this instead of a parent handle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CubeState {
    no_ai: bool,
    movable: bool,
    position: [f64; 3],
}

/// The live cube mobs' last tick, by entity id (refreshed every tick).
static CUBE_STATES: Mutex<Vec<(u32, CubeState)>> = Mutex::new(Vec::new());

/// The spawner module's config, as the game hands it over; upstream's
/// defaults until the file is read (`ASConfig`).
static CONFIG: Mutex<Option<ASConfig>> = Mutex::new(None);

/// The loaded config, or upstream's defaults before the file is read.
fn config() -> ASConfig {
    let slot = CONFIG.lock().unwrap_or_else(|poison| poison.into_inner());
    slot.unwrap_or_default()
}

fn set_config(next: ASConfig) {
    let mut slot = CONFIG.lock().unwrap_or_else(|poison| poison.into_inner());
    *slot = Some(next);
}

// ---------------------------------------------------------------------------
// The config file (ASConfig)
// ---------------------------------------------------------------------------

/// Register our config file: upstream's keys in its own file, under the folder
/// the pin binds to this mod.
pub(crate) fn on_register_configs(_host: HostSide<'_>, event: &mut RegisterConfigsEvent<'_>) {
    event
        .configs
        .push(Config::new(MOD_ID, ConfigKind::Common, DEFAULT_CONFIG_TEXT).file(CONFIG_FILE));
}

/// The game read one of the configs: ours becomes the live settings.
pub(crate) fn on_config_loading(_host: HostSide<'_>, event: &mut ConfigLoadingEvent<'_>) {
    if event.config.mod_id == MOD_ID {
        set_config(parse_config(&event.config.text));
    }
}

/// A loaded config's file changed on disk: ours is re-read.
pub(crate) fn on_config_reloading(_host: HostSide<'_>, event: &mut ConfigReloadingEvent<'_>) {
    if event.config.mod_id == MOD_ID {
        set_config(parse_config(&event.config.text));
    }
}

// ---------------------------------------------------------------------------
// Saved-data helpers (the block entity's Compound)
// ---------------------------------------------------------------------------

fn tag<'a>(nbt: &'a Tag, key: &str) -> Option<&'a Tag> {
    nbt.get(key)
}

fn int(nbt: &Tag, key: &str) -> Option<i32> {
    match tag(nbt, key) {
        Some(Tag::Int(value)) => Some(*value),
        Some(Tag::Short(value)) => Some(i32::from(*value)),
        Some(Tag::Byte(value)) => Some(i32::from(*value)),
        _ => None,
    }
}

fn float(nbt: &Tag, key: &str) -> Option<f32> {
    match tag(nbt, key) {
        Some(Tag::Float(bits)) => Some(f32::from_bits(*bits)),
        _ => None,
    }
}

fn flag(nbt: &Tag, key: &str) -> Option<bool> {
    match tag(nbt, key) {
        Some(Tag::Byte(value)) => Some(*value != 0),
        _ => None,
    }
}

fn string(nbt: &Tag, key: &str) -> Option<String> {
    match tag(nbt, key) {
        Some(Tag::String(value)) => Some(value.to_string_lossy()),
        _ => None,
    }
}

fn set(nbt: &mut Tag, key: &str, value: Tag) {
    if let Tag::Compound(map) = nbt {
        map.insert(key.into(), value);
    }
}

/// The stats a block entity stores, with vanilla's defaults for absent keys.
fn read_stats(nbt: &Tag) -> Stats {
    Stats {
        min_delay: int(nbt, "min_delay").unwrap_or(DEFAULT_MIN_DELAY),
        max_delay: int(nbt, "max_delay").unwrap_or(DEFAULT_MAX_DELAY),
        spawn_count: int(nbt, "spawn_count").unwrap_or(DEFAULT_SPAWN_COUNT),
        max_nearby: int(nbt, "max_nearby").unwrap_or(DEFAULT_MAX_NEARBY),
        player_range: int(nbt, "player_range").unwrap_or(DEFAULT_PLAYER_RANGE),
        spawn_range: int(nbt, "spawn_range").unwrap_or(DEFAULT_SPAWN_RANGE),
        initial_health: float(nbt, "initial_health").unwrap_or(1.0),
        echoing: int(nbt, "echoing").unwrap_or(0),
        ignore_players: flag(nbt, "ignore_players").unwrap_or(false),
        ignore_conditions: flag(nbt, "ignore_conditions").unwrap_or(false),
        redstone_control: flag(nbt, "redstone_control").unwrap_or(false),
        ignore_light: flag(nbt, "ignore_light").unwrap_or(false),
        no_ai: flag(nbt, "no_ai").unwrap_or(false),
        silent: flag(nbt, "silent").unwrap_or(false),
        youthful: flag(nbt, "youthful").unwrap_or(false),
        burning: flag(nbt, "burning").unwrap_or(false),
    }
}

/// Write every stat, so `/data get block` and a dropped item read them all.
fn write_stats(nbt: &mut Tag, stats: &Stats) {
    for (key, value) in [
        ("min_delay", stats.min_delay),
        ("max_delay", stats.max_delay),
        ("spawn_count", stats.spawn_count),
        ("max_nearby", stats.max_nearby),
        ("player_range", stats.player_range),
        ("spawn_range", stats.spawn_range),
        ("echoing", stats.echoing),
    ] {
        set(nbt, key, Tag::Int(value));
    }
    set(
        nbt,
        "initial_health",
        Tag::Float(stats.initial_health.to_bits()),
    );
    for (key, value) in [
        ("ignore_players", stats.ignore_players),
        ("ignore_conditions", stats.ignore_conditions),
        ("redstone_control", stats.redstone_control),
        ("ignore_light", stats.ignore_light),
        ("no_ai", stats.no_ai),
        ("silent", stats.silent),
        ("youthful", stats.youthful),
        ("burning", stats.burning),
    ] {
        set(nbt, key, Tag::Byte(i8::from(value)));
    }
}

/// A fresh spawner's block entity.
fn initial_data() -> Compound {
    let mut nbt = Tag::Compound(Compound::new());
    write_stats(&mut nbt, &Stats::default());
    set(&mut nbt, DELAY, Tag::Int(20));
    match nbt {
        Tag::Compound(map) => map,
        _ => Compound::new(),
    }
}

// ---------------------------------------------------------------------------
// The spawner item: egg types, modifiers, the vanilla bridge's data
// ---------------------------------------------------------------------------

/// The mob a spawn egg names (`SpawnEggItem.getType`): its `minecraft:entity_data`
/// component's `id`, else its item name without `_spawn_egg`. A stack that
/// removed the component names no mob.
fn egg_type(host: &dyn Host, stack: &ItemStack) -> Option<String> {
    let item = stack.item().id(host);
    let path = item.strip_suffix("_spawn_egg")?;
    if let Some(patch) = stack.components() {
        let nbt = patch.as_nbt();
        if nbt.get(&"!minecraft:entity_data".into()).is_some() {
            return None;
        }
    }
    let from_patch = stack.components().and_then(|patch| {
        match patch.as_nbt().get(&"minecraft:entity_data".into()) {
            Some(Tag::Compound(map)) => map.get(&"id".into()).cloned(),
            _ => None,
        }
    });
    let from_default = host.item_default_component(stack.item(), "minecraft:entity_data");
    let data = from_patch.or(from_default);
    match data {
        Some(Tag::Compound(map)) => match map.get(&"id".into()) {
            Some(Tag::String(id)) => Some(namespaced(&id.to_string_lossy())),
            _ => Some(namespaced(path)),
        },
        _ => Some(namespaced(path)),
    }
}

/// A spawn egg's gate on a spawner before it is used (upstream's
/// `ASEvents.handleUseItem`): an egg whose mob is in the blacklist tag is
/// refused, every other egg goes on to set the mob.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EggGate {
    Refuse,
    Allow,
}

/// The gate's decision for an egg naming `kind`, with the blacklist tag's
/// answer as `blacklisted`. An egg that names no mob has nothing to check.
fn egg_gate(kind: Option<&str>, blacklisted: impl FnOnce(&str) -> bool) -> EggGate {
    if banned(kind, blacklisted) {
        EggGate::Refuse
    } else {
        EggGate::Allow
    }
}

/// Upstream's banned-egg tooltip line and its style: `misc.apothic_spawners.banned`
/// in `ChatFormatting.GRAY`.
const BANNED_TOOLTIP: &str = "misc.apothic_spawners.banned";
const BANNED_TOOLTIP_COLOR: u32 = 0xAAAAAAFF;

/// `ASEvents.handleTooltips` through the global `item_tooltip` hook: a spawn
/// egg whose mob the blacklist names carries the banned line, the same rule
/// that refuses its use on a spawner. A modifier item carries its own lines
/// (see [`modifier_text`]).
pub(crate) fn on_item_tooltip(host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
    let kind = egg_type(host, event.stack);
    if banned(kind.as_deref(), |kind| {
        host.entity_type_in_tag(kind, BLACKLISTED_FROM_SPAWNERS)
    }) {
        event.lines.push((
            Text::translate(BANNED_TOOLTIP, Vec::new()),
            BANNED_TOOLTIP_COLOR,
        ));
    }
    let item = event.stack.item().id(host);
    let offhand = held_offhand(host);
    for line in crate::runtime::modifier_lines(&item, offhand.as_deref()) {
        event.lines.push(modifier_text(line));
    }
}

/// The item held in the local player's off hand, when the client can read it:
/// the inverse modifier's quartz catalyst.
fn held_offhand(host: &dyn ClientHost) -> Option<String> {
    let player = host.local_player()?;
    let living = host.living(player.entity())?;
    let stack = living.hand_item(host, Hand::Off)?;
    Some(stack.item().id(host))
}

/// The modifier lines' lang keys (upstream's own).
const MODIFIER_CONCAT: &str = "misc.apothic_spawners.concat";
const MODIFIER_ON: &str = "misc.apothic_spawners.on";
const MODIFIER_OFF: &str = "misc.apothic_spawners.off";
const MODIFIER_MIN: &str = "misc.apothic_spawners.min_value";
const MODIFIER_MAX: &str = "misc.apothic_spawners.max_value";
const MODIFIER_OFFHAND: &str = "misc.apothic_spawners.offhand";
const MODIFIER_NOT_CONSUMED: &str = "misc.apothic_spawners.not_consumed";
const MODIFIER_RCLICK: &str = "misc.apothic_spawners.rclick_spawner";

/// A modifier line's colours: GREEN for the stat change, as
/// `SpawnerStat.createTooltip` styles it, GRAY for the description, the bounds
/// and the hints.
const MODIFIER_STAT_COLOR: u32 = 0x55FF55FF;
const MODIFIER_HINT_COLOR: u32 = 0xAAAAAAFF;

/// One modifier line as drawn text and colour.
fn modifier_text(line: crate::runtime::ModifierLine) -> (Text, u32) {
    match line {
        crate::runtime::ModifierLine::Concat { stat, value } => {
            let name = Text::translate(stat, Vec::new());
            let text = Text::translate(MODIFIER_CONCAT, vec![Text::literal(value), name]);
            (text, MODIFIER_STAT_COLOR)
        }
        crate::runtime::ModifierLine::Flag { stat, on } => {
            let key = if on { MODIFIER_ON } else { MODIFIER_OFF };
            let name = Text::translate(stat, Vec::new());
            (Text::translate(key, vec![name]), MODIFIER_STAT_COLOR)
        }
        crate::runtime::ModifierLine::Description { stat } => {
            let key = format!("{stat}.desc");
            (Text::translate(key, Vec::new()), MODIFIER_HINT_COLOR)
        }
        crate::runtime::ModifierLine::Min(value) => {
            let text = Text::translate(MODIFIER_MIN, vec![Text::literal(value)]);
            (text, MODIFIER_HINT_COLOR)
        }
        crate::runtime::ModifierLine::Max(value) => {
            let text = Text::translate(MODIFIER_MAX, vec![Text::literal(value)]);
            (text, MODIFIER_HINT_COLOR)
        }
        crate::runtime::ModifierLine::OffHand => {
            let text = Text::translate(MODIFIER_OFFHAND, Vec::new());
            (text, MODIFIER_HINT_COLOR)
        }
        crate::runtime::ModifierLine::NotConsumed => {
            let text = Text::translate(MODIFIER_NOT_CONSUMED, Vec::new());
            (text, MODIFIER_HINT_COLOR)
        }
        crate::runtime::ModifierLine::RightClickSpawner => {
            let text = Text::translate(MODIFIER_RCLICK, Vec::new());
            (text, MODIFIER_HINT_COLOR)
        }
    }
}

/// Upstream's tooltip colors: GRAY for the Shift hint, GREEN for a stat's name
/// and value, DARK_GREEN for a flag that is on.
const STAT_HINT_COLOR: u32 = 0xAAAAAAFF;
const STAT_VALUE_COLOR: u32 = 0x55FF55FF;
const STAT_FLAG_COLOR: u32 = 0x00AA00FF;

/// The spawner data a stack carries: our `minecraft:custom_data` (the
/// silk-touch drop's saved stats), else a vanilla spawner's
/// `minecraft:block_entity_data` decoded onto our stats.
fn stack_spawner_data(stack: &ItemStack) -> Option<Tag> {
    let patch = stack.components()?;
    let nbt = patch.as_nbt();
    if let Some(Tag::Compound(custom)) = nbt.get(&"minecraft:custom_data".into()) {
        return Some(Tag::Compound(custom.clone()));
    }
    let Some(Tag::Compound(vanilla)) = nbt.get(&"minecraft:block_entity_data".into()) else {
        return None;
    };
    let saved = decode_vanilla_spawner(&Tag::Compound(vanilla.clone()));
    let mut out = Tag::Compound(Compound::new());
    write_stats(&mut out, &saved.stats);
    set(&mut out, DELAY, Tag::Int(saved.delay));
    if let Some(mob) = saved.mob {
        set(&mut out, MOB, Tag::String(mob.as_str().into()));
    }
    Some(out)
}

/// `ApothSpawnerItem.appendHoverText`: a spawner item carrying saved data
/// lists its stats while Shift is held, and a one-line hint otherwise.
pub(crate) fn on_spawner_tooltip(host: &dyn ClientHost, event: &mut mod_api::TooltipEvent<'_>) {
    let Some(data) = stack_spawner_data(event.stack) else {
        return;
    };
    if !host.modifiers().shift() {
        let hint = Text::translate(crate::runtime::SHIFT_STATS, Vec::new());
        event.lines.push((hint, STAT_HINT_COLOR));
        return;
    }
    for line in crate::runtime::stat_lines(&read_stats(&data)) {
        let color = if line.value.is_some() {
            STAT_VALUE_COLOR
        } else {
            STAT_FLAG_COLOR
        };
        let text = match line.value {
            Some(value) => {
                let name = Text::translate(line.key, Vec::new());
                let value = Text::literal(value);
                Text::translate(crate::runtime::VALUE_CONCAT, vec![name, value])
            }
            None => Text::translate(line.key, Vec::new()),
        };
        event.lines.push((text, color));
    }
}

/// `Identifier.parse`: a bare path takes the `minecraft` namespace.
fn namespaced(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// The level of the capturing enchantment on a weapon, read from its
/// `minecraft:enchantments` component (`EnchantmentHelper.getHighestLevel`;
/// the codec writes the id -> level map, optionally wrapped in `levels`).
fn capturing_level(nbt: &Tag) -> u32 {
    let Some(enchantments) = nbt.get("minecraft:enchantments") else {
        return 0;
    };
    // Pre-1.21.5 worlds wrap the map in {levels: {...}}; the codec reads both.
    let map = match enchantments.get("levels") {
        Some(Tag::Compound(map)) => map,
        _ => match enchantments {
            Tag::Compound(map) => map,
            _ => return 0,
        },
    };
    match map.get(&CAPTURING.into()) {
        Some(Tag::Int(level)) => u32::try_from(*level).unwrap_or(0),
        Some(Tag::Short(level)) => u32::try_from(*level).unwrap_or(0),
        Some(Tag::Byte(level)) => u32::try_from(*level).unwrap_or(0),
        _ => 0,
    }
}

/// A vanilla spawner's saved settings, read the way `BaseSpawner` stores them:
/// the mob in `SpawnData.entity.id`, the short `MinSpawnDelay`-family keys and
/// the `Delay` countdown.
#[derive(Clone, Debug, PartialEq)]
struct VanillaSpawner {
    mob: Option<String>,
    stats: Stats,
    delay: i32,
}

/// Decode a vanilla spawner's block entity data onto our stats.
fn decode_vanilla_spawner(nbt: &Tag) -> VanillaSpawner {
    let mob = nbt
        .get("SpawnData")
        .and_then(|spawn| spawn.get("entity"))
        .and_then(|entity| entity.get("id"))
        .and_then(|id| match id {
            Tag::String(id) => Some(namespaced(&id.to_string_lossy())),
            _ => None,
        });
    VanillaSpawner {
        mob,
        stats: Stats {
            min_delay: int(nbt, "MinSpawnDelay").unwrap_or(DEFAULT_MIN_DELAY),
            max_delay: int(nbt, "MaxSpawnDelay").unwrap_or(DEFAULT_MAX_DELAY),
            spawn_count: int(nbt, "SpawnCount").unwrap_or(DEFAULT_SPAWN_COUNT),
            max_nearby: int(nbt, "MaxNearbyEntities").unwrap_or(DEFAULT_MAX_NEARBY),
            player_range: int(nbt, "RequiredPlayerRange").unwrap_or(DEFAULT_PLAYER_RANGE),
            spawn_range: int(nbt, "SpawnRange").unwrap_or(DEFAULT_SPAWN_RANGE),
            ..Stats::default()
        },
        delay: int(nbt, "Delay").unwrap_or_default(),
    }
}

/// The held stack of the other hand, for the inverse-modifier catalyst.
fn offhand_item(host: &mut dyn ServerHost, player: u128) -> Option<String> {
    let place = ItemPlace::PlayerHand {
        player,
        hand: Hand::Off,
    };
    let resource = place.resource(host)?;
    let stack = resource.to_stack(1)?;
    Some(stack.item().id(&*host))
}

/// Spend one of the clicked stack unless the player is creative.
fn consume(host: &mut dyn ServerHost, player: u128, hand: Hand, stack: &ItemStack) -> bool {
    let creative = host
        .player(player)
        .and_then(|player| player.is_creative(&*host))
        .unwrap_or(false);
    if creative {
        return true;
    }
    let resource = ItemResource::of(stack);
    let place = ItemPlace::PlayerHand { player, hand };
    host.transaction(|host, tx| -> Result<(), ()> {
        if place.extract(host, tx, &resource, 1) == 1 {
            Ok(())
        } else {
            Err(())
        }
    })
    .is_ok()
}

/// The vanilla spawner's stats and mob, read from its saved data.
fn vanilla_spawner_data(host: &mut dyn ServerHost, pos: [i32; 3]) -> Option<(String, Stats, i32)> {
    let level = host.level(host.dimension())?;
    let entity = host.block_entity(level, pos)?;
    let data = entity.data(&*host)?;
    let saved = decode_vanilla_spawner(&Tag::Compound(data));
    Some((saved.mob.unwrap_or_default(), saved.stats, saved.delay))
}

/// The saved data our spawner item carries: every stat plus the mob and
/// delay. `drop_empty` is `Spawners Drop Empty`: the contained entity is
/// cleared, as upstream empties `spawnPotentials` and `nextSpawnData` and
/// zeroes `spawnDelay`, while the stats stay.
fn carried_data(nbt: &Tag, drop_empty: bool) -> Compound {
    let mut saved = Tag::Compound(Compound::new());
    write_stats(&mut saved, &read_stats(nbt));
    let Tag::Compound(mut out) = saved else {
        return Compound::new();
    };
    if drop_empty {
        out.insert(DELAY.into(), Tag::Int(0));
        return out;
    }
    if let Some(delay) = int(nbt, DELAY) {
        out.insert(DELAY.into(), Tag::Int(delay));
    }
    if let Some(mob) = string(nbt, MOB) {
        out.insert(MOB.into(), Tag::String(mob.as_str().into()));
    }
    out
}

/// `stack` carrying `data` in `minecraft:custom_data`.
fn with_custom_data(mut stack: ItemStack, data: Compound) -> ItemStack {
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    let _ = stack.apply_components(&patch);
    stack
}

// ---------------------------------------------------------------------------
// The explosion: spare the spawner, count down, detonate
// ---------------------------------------------------------------------------

/// Arm `pos` for the detonation at this tick's end.
fn arm(dimension: String, pos: [i32; 3]) {
    let mut armed = ARMED_SPAWNERS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if !armed
        .iter()
        .any(|(dim, at)| *dim == dimension && *at == pos)
    {
        armed.push((dimension, pos));
    }
}

/// The block entity data a vanilla spawner carries once a blast converts it:
/// its settings decoded onto our stats, its countdown and mob, and the
/// instability the blast starts (`ApothSpawnerTile.beginInstability`).
fn armed_from_vanilla(nbt: &Tag) -> Compound {
    let saved = decode_vanilla_spawner(nbt);
    let mut out = Tag::Compound(Compound::new());
    write_stats(&mut out, &saved.stats);
    set(&mut out, DELAY, Tag::Int(saved.delay));
    if let Some(mob) = saved.mob {
        set(&mut out, MOB, Tag::String(mob.as_str().into()));
    }
    set(
        &mut out,
        UNSTABLE,
        Tag::Int(crate::runtime::began_instability(STABLE)),
    );
    match out {
        Tag::Compound(map) => map,
        _ => Compound::new(),
    }
}

/// An explosion about to break blocks: every Apothic Spawner in its blast is
/// spared and begins (or keeps) its countdown, as upstream's
/// `ApothSpawnerBlock.onBlockExploded` does by not removing the block. A
/// vanilla spawner is upstream's spawner too (the block entity is replaced at
/// runtime), so the bridge converts it in place and arms it the same way. The
/// position is removed from the blast, which is the only hook that can spare a
/// block (the per-block `on_block_exploded` runs after the blast decided, and
/// the engine sets air afterwards).
pub(crate) fn on_explosion_detonate(
    host: &mut dyn ServerHost,
    event: &mut ExplosionDetonateEvent<'_>,
) {
    let Some(level) = host.level(event.dimension) else {
        return;
    };
    let dimension = event.dimension.to_owned();
    let mut spared = Vec::new();
    for pos in event.blocks.iter() {
        let Some(block) = level.block(&*host, *pos).map(|key| key.id(&*host)) else {
            continue;
        };
        if block == VANILLA_SPAWNER {
            let Some(entity) = host.block_entity(level, *pos) else {
                continue;
            };
            let Some(data) = entity.data(&*host) else {
                continue;
            };
            let armed = armed_from_vanilla(&Tag::Compound(data));
            let Some(key) = host.block_key(SPAWNER) else {
                continue;
            };
            let Some(state) = host.block_state_default(key) else {
                continue;
            };
            let placed = level.set_block(
                host,
                *pos,
                state,
                BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
            );
            if !placed.unwrap_or(false) {
                continue;
            }
            if let Some(entity) = host.block_entity(level, *pos) {
                let _ = entity.replace_data(host, armed);
            }
            spared.push(*pos);
            continue;
        }
        if block != SPAWNER {
            continue;
        }
        let Some(entity) = host.block_entity(level, *pos) else {
            continue;
        };
        let Some(mut data) = entity.data(&*host) else {
            continue;
        };
        let mut tag = Tag::Compound(data.clone());
        let started = crate::runtime::began_instability(int(&tag, UNSTABLE).unwrap_or(STABLE));
        set(&mut tag, UNSTABLE, Tag::Int(started));
        if let Tag::Compound(map) = tag {
            data = map;
        }
        let _ = entity.replace_data(host, data);
        spared.push(*pos);
    }
    event.blocks.retain(|pos| !spared.contains(pos));
    for pos in spared {
        arm(dimension.clone(), pos);
    }
}

/// The end of a level tick: detonations armed during it finish here, outside
/// the ticking block entity's borrow.
pub(crate) fn on_level_tick_post(host: &mut dyn ServerHost, level: LevelRef) {
    // A split's children join in the tick their parent died in: a record still
    // unclaimed at the tick's end must not tag a later join.
    PENDING_SPLITS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clear();
    let dimension = host.dimension().to_owned();
    let due: Vec<[i32; 3]> = {
        let mut armed = ARMED_SPAWNERS
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut *armed)
            .into_iter()
            .partition(|(dim, _)| *dim == dimension);
        *armed = rest;
        mine.into_iter().map(|(_, pos)| pos).collect()
    };
    for pos in due {
        detonate(host, level, pos);
    }
}

/// Upstream's `detonateUnstable`: remove the spawner, blast radius 8, spawn a
/// cluster of the contained mob, then scatter the unstable loot table.
fn detonate(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    let Some(entity) = host.block_entity(level, pos) else {
        return;
    };
    let Some(data) = entity.data(&*host) else {
        return;
    };
    let nbt = Tag::Compound(data);
    if int(&nbt, UNSTABLE) != Some(ARMED) {
        return;
    }
    let mob = string(&nbt, MOB);
    let centre = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
    ];
    // `level.removeBlock(pos, false)` first, so the blast cannot re-arm this one.
    if let Some(air) = host
        .block_key("minecraft:air")
        .and_then(|key| host.block_state_default(key))
    {
        let _ = level.set_block(
            host,
            pos,
            air,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        );
    }
    let _ = level.explode(
        host,
        None,
        centre,
        INSTABILITY_RADIUS,
        false,
        ExplosionInteraction::Block,
        ExplosionSettings::default(),
    );
    if let Some(mob) = mob.filter(|mob| host.entity_type_exists(mob)) {
        for _ in 0..UNSTABLE_MOB_COUNT {
            let (dx, dy, dz) = level
                .with_random(host, |random| {
                    (
                        (random.next_double() - random.next_double()) * 1.5,
                        random.next_double() - 0.5,
                        (random.next_double() - random.next_double()) * 1.5,
                    )
                })
                .unwrap_or((0.0, 0.0, 0.0));
            let at = [centre[0] + dx, f64::from(pos[1]) + dy, centre[2] + dz];
            let _ = level.spawn_mob(host, &mob, at, SpawnReason::Spawner);
        }
    }
    let rolled = level
        .roll_loot(host, UNSTABLE_LOOT, centre, None, None)
        .ok()
        .flatten()
        .unwrap_or_default();
    for stack in rolled {
        let (offset, motion) = level
            .with_random(host, |random| {
                (
                    [
                        (random.next_double() - random.next_double()) * LOOT_SCATTER_RADIUS,
                        random.next_double() * 0.5,
                        (random.next_double() - random.next_double()) * LOOT_SCATTER_RADIUS,
                    ],
                    [
                        (random.next_double() - 0.5) * 0.4,
                        0.2 + random.next_double() * 0.3,
                        (random.next_double() - 0.5) * 0.4,
                    ],
                )
            })
            .unwrap_or(([0.0; 3], [0.0; 3]));
        let _ = level.spawn_item_with_motion(
            host,
            centre[0] + offset[0],
            centre[1] + offset[1],
            centre[2] + offset[2],
            stack,
            motion,
            10,
        );
    }
}

// ---------------------------------------------------------------------------
// The block entity's tick: the spawn loop
// ---------------------------------------------------------------------------

/// The kind id of `entity`, if the level knows its type.
fn entity_kind(host: &dyn Host, entity: mod_api::EntityRef) -> Option<String> {
    let key = entity.kind(host)?;
    Some(key.id(host))
}

/// The mob modifiers the stats ask for, applied to a fresh spawn.
fn apply_spawned(host: &mut dyn ServerHost, entity: mod_api::EntityRef, stats: &Stats) {
    if (stats.youthful || stats.no_ai)
        && let Some(mob) = host.mob(entity)
    {
        if stats.youthful {
            mob.set_baby(&mut *host, true);
        }
        if stats.no_ai {
            mob.set_no_ai(&mut *host, true);
        }
    }
    if stats.no_ai {
        // Upstream stamps `apotheosis:movable` on the no-AI mobs it made, self
        // and passengers: such a mob keeps its own input, refuses teleports and
        // passes the flag to its split children.
        let _ = entity.add_tag(&mut *host, MOVABLE_TAG);
        if let Some(passengers) = entity.passengers(&*host) {
            for passenger in passengers {
                let _ = passenger.add_tag(&mut *host, MOVABLE_TAG);
            }
        }
    }
    if stats.silent {
        entity.set_silent(&mut *host, true);
    }
    if stats.burning {
        entity.set_remaining_fire_ticks(&mut *host, 32_000);
    }
    if stats.initial_health < 1.0
        && let Some(living) = host.living(entity)
        && let Some(max) = living.max_health(&*host)
    {
        living.set_health(&mut *host, health_for(max, stats.initial_health));
    }
    // Upstream stamps the echoing level on the mobs it made (persistent data);
    // the death hooks read it back.
    if stats.echoing > 0 {
        let _ = entity.add_tag(&mut *host, &echoing_tag(stats.echoing));
    }
}

/// `Monster.isDarkEnoughToSpawn` from the pin's own light reads at `target`:
/// the sky and block light layers, the level's sky darken and thundering state,
/// and the dimension's `monster_spawn_light_level` and block-light limit.
fn dark_at(host: &mut dyn ServerHost, level: LevelRef, target: [i32; 3]) -> Option<bool> {
    let sky = level.brightness(&*host, LightLayer::Sky, target)?;
    let block = level.brightness(&*host, LightLayer::Block, target)?;
    let sky_darken = level.get_sky_darken(&*host)?;
    let thundering = level.is_thundering(&*host).unwrap_or(false);
    let dim = level.dimension_type(&*host)?;
    let (low, high) = dim.monster_spawn_light_level?;
    let (sky_roll, threshold) = level.with_random(&mut *host, |random| {
        let span = (high - low + 1).max(1);
        (
            random.next_int_bound(32).unwrap_or(0),
            low + random.next_int_bound(span).unwrap_or(0),
        )
    })?;
    eprintln!(
        "[apothic-light-probe] at={target:?} sky={sky} block={block} darken={sky_darken} thunder={thundering} limit={} range=({low},{high}) roll={sky_roll} threshold={threshold}",
        dim.monster_spawn_block_light_limit
    );
    Some(dark_enough(
        sky,
        block,
        sky_darken,
        thundering,
        dim.monster_spawn_block_light_limit,
        threshold,
        sky_roll,
    ))
}

/// `ApothSpawnerTile.checkSpawnPositionSpawner` / `checkSpawnRules` for one
/// candidate: `ignore_conditions` skips the condition check, `ignore_light`
/// skips its light half, and a species outside the light-rule table has no
/// check at this pin. An unreadable light level does not block a spawn.
fn spawn_conditions_allow(
    host: &mut dyn ServerHost,
    level: LevelRef,
    stats: &Stats,
    mob: &str,
    target: [i32; 3],
) -> bool {
    if stats.ignore_conditions || stats.ignore_light || !is_light_rule_monster(mob) {
        return true;
    }
    let Some(dark) = dark_at(host, level, target) else {
        return true;
    };
    passes_spawn_conditions(mob, false, false, dark)
}

/// One server tick of our spawner: the instability countdown first, then the
/// stats-gated spawn loop. True when the saved data changed.
fn tick(host: &mut dyn ServerHost, pos: [i32; 3], saved: &mut Tag) -> bool {
    let unstable = int(saved, UNSTABLE).unwrap_or(STABLE);
    if unstable != STABLE {
        let (next, detonate) = crate::runtime::unstable_tick(unstable);
        set(saved, UNSTABLE, Tag::Int(next));
        if detonate {
            arm(host.dimension().to_owned(), pos);
        }
        return next != unstable;
    }
    let Some(mob) = string(saved, MOB) else {
        return false;
    };
    let stats = read_stats(saved);
    let Some(level) = host.level(host.dimension()) else {
        return false;
    };
    let centre = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
    ];
    let range = f64::from(stats.player_range.max(0));
    let player_near = host.players().server_players().iter().any(|player| {
        player.entity().position(&*host).is_some_and(|at| {
            (at[0] - centre[0]).powi(2) + (at[1] - centre[1]).powi(2) + (at[2] - centre[2]).powi(2)
                <= range * range
        })
    });
    let powered = level.has_neighbor_signal(&*host, pos);
    if !activated(
        stats.ignore_players,
        player_near,
        stats.redstone_control,
        powered,
    ) {
        return false;
    }
    let span = (stats.max_delay - stats.min_delay).max(1);
    let roll = level
        .with_random(&mut *host, |random| random.next_int_bound(span))
        .and_then(Result::ok)
        .unwrap_or(0);
    let delay = int(saved, DELAY).unwrap_or(20);
    let (delay, due) = next_delay(delay, stats.min_delay, stats.max_delay, roll);
    set(saved, DELAY, Tag::Int(delay));
    if !due {
        return true;
    }
    let extent = f64::from(stats.spawn_range.max(0)) + 1.0;
    let nearby = level
        .entities_in(
            &*host,
            [centre[0] - extent, centre[1] - 2.0, centre[2] - extent],
            [centre[0] + extent, centre[1] + 2.0, centre[2] + extent],
        )
        .map(|list| {
            list.iter()
                .filter(|entity| entity_kind(&*host, **entity).as_deref() == Some(mob.as_str()))
                .filter(|entity| {
                    entity.position(&*host).is_some_and(|at| {
                        in_spawn_area(
                            pos,
                            [
                                at[0].floor() as i32,
                                at[1].floor() as i32,
                                at[2].floor() as i32,
                            ],
                            stats.spawn_range,
                        )
                    })
                })
                .count()
        })
        .unwrap_or(0);
    if nearby >= usize::try_from(stats.max_nearby.max(1)).unwrap_or(1) {
        return true;
    }
    let mut spawned = 0;
    for _ in 0..stats.spawn_count.max(1) {
        let span = 2 * stats.spawn_range.max(0) + 1;
        let (dx, dy, dz) = level
            .with_random(&mut *host, |random| {
                (
                    random.next_int_bound(span).unwrap_or(0) - stats.spawn_range,
                    random.next_int_bound(3).unwrap_or(0) - 1,
                    random.next_int_bound(span).unwrap_or(0) - stats.spawn_range,
                )
            })
            .unwrap_or((0, 0, 0));
        let target = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
        if !level.is_loaded(&*host, target) {
            continue;
        }
        let clear = (0..2).all(|up| {
            level
                .block(&*host, [target[0], target[1] + up, target[2]])
                .map(|key| is_air(&key.id(&*host)))
                .unwrap_or(false)
        });
        if !clear {
            continue;
        }
        if !spawn_conditions_allow(host, level, &stats, &mob, target) {
            continue;
        }
        let at = [
            f64::from(target[0]) + 0.5,
            f64::from(target[1]),
            f64::from(target[2]) + 0.5,
        ];
        if let Some(entity) = level.spawn_mob(&mut *host, &mob, at, SpawnReason::Spawner) {
            apply_spawned(host, entity, &stats);
            spawned += 1;
        }
    }
    if spawned > 0 {
        host.block_entity_sync(pos);
    }
    true
}

/// Vanilla's air test by block id.
fn is_air(id: &str) -> bool {
    matches!(
        id,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

// ---------------------------------------------------------------------------
// The Parts
// ---------------------------------------------------------------------------

/// The spawner surface, attached to our block and to `minecraft:spawner` (the
/// bridge).
pub(crate) struct SpawnerPart;

#[mod_api::horizon_part]
impl BlockPart for SpawnerPart {
    /// A right click on our spawner: a spawn egg sets its mob, a modifier item
    /// changes one stat (quartz in the offhand inverts it).
    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        let click = event.click;
        let stack = click.stack?;
        let level = host.level(host.dimension())?;
        let block = level.block(&*host, click.pos).map(|key| key.id(&*host))?;
        let item = stack.item().id(&*host);
        // Upstream's `handleUseItem`: a spawn egg whose mob is blacklisted
        // cannot be used on a spawner. The mixin makes every spawner an
        // `ApothSpawnerTile`, so the refusal covers the vanilla bridge too.
        // `Consume`, not `Fail`: the pin maps a Part's `Fail` back to the
        // block's `Pass` (native_hooks::block_use_result), and the spawn-egg
        // item use would then run and spend the egg (a spawn egg's `use` has
        // no block-entity path for our mod spawner, so it drops the mob into
        // the world instead). `Consume` ends the click here, as upstream's
        // cancelled event does, with no arm swing.
        if item.ends_with("_spawn_egg") {
            let kind = egg_type(&*host, stack);
            let gate = egg_gate(kind.as_deref(), |kind| {
                host.entity_type_in_tag(kind, BLACKLISTED_FROM_SPAWNERS)
            });
            if gate == EggGate::Refuse {
                return Some(InteractionResult::Consume);
            }
        }
        if block == VANILLA_SPAWNER {
            return convert_vanilla(host, level, click.pos, click.player, click.hand, stack);
        }
        if block != SPAWNER {
            return None;
        }
        if item.ends_with("_spawn_egg") {
            let kind = egg_type(&*host, stack)?;
            if !host.entity_type_exists(&kind) {
                return None;
            }
            let entity = host.block_entity(level, click.pos)?;
            let mut data = entity.data(&*host)?;
            data.insert(MOB.into(), Tag::String(kind.as_str().into()));
            let _ = entity.replace_data(host, data);
            if consume(host, click.player, click.hand, stack) {
                host.block_entity_sync(click.pos);
            }
            return Some(InteractionResult::Success);
        }
        let offhand = offhand_item(host, click.player);
        let change = change_for(&stack.item().id(&*host), offhand.as_deref())?;
        let entity = host.block_entity(level, click.pos)?;
        let mut data = entity.data(&*host)?;
        let mut saved = Tag::Compound(data.clone());
        let mut stats = read_stats(&saved);
        if !apply(&mut stats, change) {
            return None;
        }
        write_stats(&mut saved, &stats);
        if let Tag::Compound(map) = saved {
            data = map;
        }
        // A refused write must not spend the player's item.
        if !matches!(entity.replace_data(host, data), Ok(true)) {
            return None;
        }
        if consume(host, click.player, click.hand, stack) {
            host.block_entity_sync(click.pos);
        }
        Some(InteractionResult::Success)
    }

    /// A silk-touch break of a vanilla spawner: drop our spawner carrying its
    /// mob and settings. `Some(true)` says this Part removed the block itself.
    /// On our own spawner the wear the config demands is applied on top of
    /// vanilla's own point (`None` lets vanilla remove the block).
    fn on_destroyed_by_player(
        &self,
        host: &mut dyn ServerHost,
        event: &mut OnDestroyedByPlayerEvent<'_>,
    ) -> Option<bool> {
        let level = host.level(host.dimension())?;
        let block = level.block(&*host, event.pos).map(|key| key.id(&*host))?;
        let config = config();
        let tool_silk = event.tool.map(silk_touch_level).unwrap_or(0);
        let harvest = harvests_spawner(config.spawner_silk_level, tool_silk);
        if block == SPAWNER {
            // ApothSpawnerBlock.playerDestroy: after vanilla's own wear point,
            // a silk harvest costs the rest of the configured damage.
            let extra = extra_silk_damage(config.spawner_silk_damage);
            if harvest
                && event.tool.is_some()
                && extra > 0
                && let Some(player) = host.player(event.player)
                && let Some(living) = host.living(player.entity())
            {
                let _ = living.hurt_and_break(host, EquipmentSlot::MainHand, extra);
            }
            return None;
        }
        if block != VANILLA_SPAWNER {
            return None;
        }
        if !harvest {
            return None;
        }
        let entity = host.block_entity(level, event.pos)?;
        let data = entity.data(&*host)?;
        let saved = decode_vanilla_spawner(&Tag::Compound(data));
        let mut carried = Tag::Compound(Compound::new());
        write_stats(&mut carried, &saved.stats);
        set(&mut carried, DELAY, Tag::Int(saved.delay));
        if let Some(mob) = saved.mob {
            set(&mut carried, MOB, Tag::String(mob.as_str().into()));
        }
        if let Some(air) = host
            .block_key("minecraft:air")
            .and_then(|key| host.block_state_default(key))
        {
            let _ = level.set_block(
                host,
                event.pos,
                air,
                BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
            );
        }
        let Some(item) = host.item_key(&mod_api::Identifier::parse(SPAWNER).ok()?) else {
            return Some(true);
        };
        let Some(stack) = ItemStack::new(item, 1) else {
            return Some(true);
        };
        let stack = with_custom_data(stack, carried_data(&carried, config.spawners_drop_empty));
        let centre = [
            f64::from(event.pos[0]) + 0.5,
            f64::from(event.pos[1]) + 0.5,
            f64::from(event.pos[2]) + 0.5,
        ];
        let _ = level.spawn_item(host, centre[0], centre[1], centre[2], stack, 10);
        // The break is replaced, so vanilla's own wear point never runs: the
        // bridge applies the whole configured damage itself.
        if event.tool.is_some()
            && let Some(player) = host.player(event.player)
            && let Some(living) = host.living(player.entity())
        {
            let _ = living.hurt_and_break(
                host,
                EquipmentSlot::MainHand,
                silk_damage(config.spawner_silk_damage),
            );
        }
        Some(true)
    }
}

/// The vanilla-spawner bridge: our spawner item converts it in place.
fn convert_vanilla(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    player: u128,
    hand: Hand,
    stack: &ItemStack,
) -> Option<InteractionResult> {
    if stack.item().id(&*host) != SPAWNER {
        return None;
    }
    let (mob, stats, delay) = vanilla_spawner_data(host, pos)?;
    let state = host.block_state_default(host.block_key(SPAWNER)?)?;
    if !level
        .set_block(
            host,
            pos,
            state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        )
        .unwrap_or(false)
    {
        return None;
    }
    if let Some(entity) = host.block_entity(level, pos) {
        let mut data = entity.data(&*host).unwrap_or_default();
        let mut saved = Tag::Compound(data.clone());
        write_stats(&mut saved, &stats);
        set(&mut saved, DELAY, Tag::Int(delay));
        if !mob.is_empty() {
            set(&mut saved, MOB, Tag::String(mob.as_str().into()));
        }
        if let Tag::Compound(map) = saved {
            data = map;
        }
        let _ = entity.replace_data(host, data);
    }
    if consume(host, player, hand, stack) {
        host.block_entity_sync(pos);
    }
    Some(InteractionResult::Success)
}

/// The silk-touch level of a tool from its own component patch (no host in the
/// drops hook). The 26.3 map is `{id: level}`; the pre-1.21.5 `{levels: {…}}`
/// wrapper is read too. A tool's enchantments are always its own patch.
fn silk_touch_level(tool: &ItemStack) -> i32 {
    let Some(patch) = tool.components() else {
        return 0;
    };
    let nbt = patch.as_nbt();
    let Some(Tag::Compound(map)) = nbt.get(&"minecraft:enchantments".into()) else {
        return 0;
    };
    let wrapped = map.iter().find_map(|(key, value)| match value {
        Tag::Compound(inner) if key.to_string_lossy() == "levels" => Some(inner),
        _ => None,
    });
    wrapped
        .unwrap_or(map)
        .iter()
        .find(|(key, _)| {
            matches!(
                key.to_string_lossy().as_str(),
                "minecraft:silk_touch" | "silk_touch"
            )
        })
        .and_then(|(_, value)| match value {
            Tag::Int(level) => Some(*level),
            _ => None,
        })
        .unwrap_or(0)
}

/// A block broke: a silk-touch break of our spawner keeps its stats on the
/// dropped item; without the configured silk level it drops nothing, as
/// vanilla's spawner does. (`Spawners Drop Empty` clears the contained entity
/// from the carried data.)
pub(crate) fn on_block_drops(level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
    let Some(block) = level.state_block(event.state) else {
        return Flow::Continue;
    };
    if block != SPAWNER {
        return Flow::Continue;
    }
    let config = config();
    let tool_silk = event.tool.map(silk_touch_level).unwrap_or(0);
    if !harvests_spawner(config.spawner_silk_level, tool_silk) {
        event.drops.clear();
        return Flow::Continue;
    }
    let data = event
        .block_entity
        .and_then(|entity| level.block_entity_data(entity));
    let Some(data) = data else {
        return Flow::Continue;
    };
    let carried = carried_data(&Tag::Compound(data), config.spawners_drop_empty);
    for drop in event.drops.iter_mut() {
        drop.stack = with_custom_data(drop.stack.clone(), carried.clone());
    }
    Flow::Continue
}

/// A mob died: a kill with the capturing enchantment may drop its spawn egg
/// (`ASEvents.handleCapturing`). The egg joins the death drops, so it spawns
/// exactly as the mob's own drops do.
pub(crate) fn on_living_drops(host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) -> Flow {
    let Some(causing) = u32::try_from(event.source.causing)
        .ok()
        .filter(|id| *id != 0)
    else {
        return Flow::Continue;
    };
    if host.entity_type_in_tag(event.kind, BLACKLISTED_FROM_SPAWNERS) {
        return Flow::Continue;
    }
    let Some(attacker) = host.entity(causing) else {
        return Flow::Continue;
    };
    let Some(living) = host.living(attacker) else {
        return Flow::Continue;
    };
    let Some(weapon) = living.hand_item(&*host, Hand::Main) else {
        return Flow::Continue;
    };
    let Some(capturing) = EnchantmentEffect::new(CAPTURING) else {
        return Flow::Continue;
    };
    if !ItemResource::of(&weapon).has_enchantment_effect(&*host, capturing) {
        return Flow::Continue;
    }
    let level = match weapon.components() {
        Some(patch) => capturing_level(&Tag::Compound(patch.as_nbt().clone())),
        None => 0,
    };
    if level == 0 {
        return Flow::Continue;
    }
    let egg = crate::runtime::spawn_egg_for(event.kind);
    let Ok(egg_id) = Identifier::parse(&egg) else {
        return Flow::Continue;
    };
    let Some(egg_item) = host.item_key(&egg_id) else {
        return Flow::Continue;
    };
    let Some(entity) = host.entity(event.entity) else {
        return Flow::Continue;
    };
    let Some(position) = entity.position(&*host) else {
        return Flow::Continue;
    };
    let Some(level_ref) = entity.level(&*host) else {
        return Flow::Continue;
    };
    let roll = level_ref
        .with_random(&mut *host, |random| random.next_float())
        .unwrap_or(1.0);
    if !crate::runtime::captures(roll, level) {
        return Flow::Continue;
    }
    // Vanilla's item entity motion for a drop, with its pickup delay.
    let motion = [0.0, 0.2, 0.0];
    event
        .drops
        .push(ItemDrop::new(ItemStack::of(egg_item), position, motion, 10));
    Flow::Continue
}

/// The echoing level stamped on `entity` by the spawner that made it.
fn echoing_of(host: &dyn Host, entity: mod_api::EntityRef) -> i32 {
    entity
        .tags(host)
        .map(|tags| echoing_level(tags.iter().map(String::as_str)))
        .unwrap_or(0)
}

/// A mob's loot table rolled: an echoing mob rolls it once more per level
/// (`ASEvents.handleEchoing` re-runs `LivingEntity.dropFromLootTable`). The
/// extra stacks join the drop list, so they spawn exactly as the table's own
/// do. The re-roll carries the mob as THIS_ENTITY but no killer (the pin's
/// roll takes no killer context), so looting and other killer-conditional
/// entries do not apply to the extra rolls.
pub(crate) fn on_loot_drops(host: &mut dyn ServerHost, event: &mut LootDropsEvent<'_>) {
    let Some((id, _)) = event.context.entity else {
        return;
    };
    let Some(entity) = host.entity(id) else {
        return;
    };
    let echoes = echoing_of(&*host, entity);
    if echoes <= 0 {
        return;
    }
    let table = event.context.table;
    if table.is_empty() {
        return;
    }
    let origin = event.context.origin;
    let tool = event.context.tool;
    let Some(level) = entity.level(&*host) else {
        return;
    };
    for _ in 0..echoing_rolls(echoes) {
        match level.roll_loot(host, table, origin, tool, Some(entity)) {
            Ok(Some(stacks)) => event.drops.extend(stacks),
            _ => return,
        }
    }
}

/// A mob's experience is about to drop: an echoing mob's is multiplied by
/// `1 + levels` (`ASEvents.handleEchoingXp`).
pub(crate) fn on_living_experience_drop(
    host: &mut dyn ServerHost,
    event: &mut LivingExperienceDropEvent<'_>,
) -> Flow {
    let Some(entity) = host.entity(event.entity) else {
        return Flow::Continue;
    };
    let echoes = echoing_of(&*host, entity);
    if echoes > 0 {
        event.amount = echoed_experience(event.amount, echoes);
    }
    Flow::Continue
}

/// A mob is being finalized: one a spawner made carries [`SPAWNER_SPAWNED_TAG`]
/// so its despawn check can know its origin later (upstream reads
/// `Mob.getSpawnType`, which is not saved).
pub(crate) fn on_finalize_spawn(_host: &dyn Host, event: &mut FinalizeSpawnEvent<'_>) -> Flow {
    if matches!(event.reason, SpawnReason::Spawner) {
        let _ = event.edits.add_tag(event.mob, SPAWNER_SPAWNED_TAG);
    }
    Flow::Continue
}

/// A mob is about to run its despawn check: a spawner-spawned one is kept
/// while `Entity Despawn Delay` has not elapsed (`ASEvents.onDespawn`). The
/// peaceful mode discard stays vanilla's, as upstream leaves it.
pub(crate) fn on_mob_despawn(host: &dyn Host, event: &mut MobDespawnEvent<'_>) {
    let delay = config().entity_despawn_delay;
    let Some(tick_count) = event.mob.entity().tick_count(host) else {
        return;
    };
    // Nothing is denied past the delay: skip the tag read.
    if tick_count > delay {
        return;
    }
    let difficulty = host
        .level(event.dimension)
        .and_then(|level| level.difficulty(host));
    if difficulty == Some("peaceful") && host.entity_type_is_enemy(event.kind) {
        return;
    }
    let spawner_spawned = event
        .mob
        .entity()
        .tags(host)
        .is_some_and(|tags| tags.iter().any(|tag| tag == SPAWNER_SPAWNED_TAG));
    if despawn_denied(delay, tick_count, spawner_spawned) {
        *event.result = Despawn::Deny;
    }
}

// ---------------------------------------------------------------------------
// The movable no-AI mob: the flag's teleport refusals and its split children
// ---------------------------------------------------------------------------

/// Whether `entity` carries the movable flag.
fn is_movable(host: &dyn Host, entity: mod_api::EntityRef) -> bool {
    movable(entity.tags(host).unwrap_or_default())
}

/// Whether `entity` is a no-AI mob carrying the movable flag: the only shape
/// whose teleport is refused. A non-mob (a player, an armor stand) has no
/// no-AI state and is never refused.
fn is_dumb(host: &dyn Host, entity: mod_api::EntityRef) -> bool {
    let no_ai = host.mob(entity).and_then(|mob| mob.no_ai(host)) == Some(true);
    refuses_teleport(no_ai, is_movable(host, entity))
}

/// Remember (or forget) an entity's refusal for the ender teleport hook.
fn cache_dumb(entity: u32, refused: bool) {
    let mut cache = DUMB_ENTITIES
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    cache.retain(|id| *id != entity);
    if refused {
        cache.push(entity);
    }
}

/// The cached refusal of an entity.
fn cached_dumb(entity: u32) -> bool {
    DUMB_ENTITIES
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .contains(&entity)
}

/// Whether the ender teleport hook serves this kind: the mobs whose own
/// teleport goes through it (an enderman's, a shulker's).
fn ender_teleporter(kind: &str) -> bool {
    matches!(kind, "minecraft:enderman" | "minecraft:shulker")
}

/// Whether a kind is one of the cube mobs that split when they die.
fn splits_on_death(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:slime" | "minecraft:magma_cube" | "minecraft:sulfur_cube"
    )
}

/// Keep a cube mob's last tick for its split.
fn cache_cube_state(entity: u32, state: CubeState) {
    let mut states = CUBE_STATES
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    states.retain(|(id, _)| *id != entity);
    states.push((entity, state));
    if states.len() > 64 {
        states.remove(0);
    }
}

/// A cube mob's last tick, if it ticked recently.
fn cube_state(entity: u32) -> Option<CubeState> {
    CUBE_STATES
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .iter()
        .find(|(id, _)| *id == entity)
        .map(|(_, state)| *state)
}

/// A mob is about to tick: read what the hooks that get no game host need -
/// the movable flag of the ender teleporters, and a cube mob's state for its
/// split, which runs after the body has left the level.
pub(crate) fn on_entity_tick_pre(
    host: &mut dyn ServerHost,
    event: &mut EntityTickPreEvent<'_>,
) -> Flow {
    let Some(entity) = host.entity(event.entity) else {
        return Flow::Continue;
    };
    if ender_teleporter(event.kind) {
        cache_dumb(event.entity, is_dumb(&*host, entity));
    }
    if splits_on_death(event.kind) {
        cache_cube_state(
            event.entity,
            CubeState {
                no_ai: host.mob(entity).and_then(|mob| mob.no_ai(&*host)) == Some(true),
                movable: is_movable(&*host, entity),
                position: entity.position(&*host).unwrap_or_default(),
            },
        );
    }
    Flow::Continue
}

/// Opts in to `entity_tick_pre`/`entity_tick_post`: without it the game tells
/// no entity's tick.
pub(crate) fn on_entity_tick_listened(
    _host: &mut dyn ServerHost,
    event: &mut EntityTickListenedEvent,
) {
    event.listened = true;
}

/// An enderman or shulker is about to teleport on its own: a no-AI movable one
/// is refused (`ASEvents.dumbMobsCantTeleport` cancels
/// `EntityTeleportEvent.EnderEntity`).
pub(crate) fn on_ender_entity_teleport(
    _context: &dyn LoopContext,
    event: &mut EnderEntityTeleportEvent<'_>,
) -> Flow {
    if cached_dumb(event.entity) {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

/// A `/tp` or `/teleport` is about to move an entity: a no-AI movable mob
/// stays (`EntityTeleportEvent.TeleportCommand`).
pub(crate) fn on_teleport_command(
    host: &mut dyn ServerHost,
    event: &mut TeleportCommandEvent<'_>,
) -> Flow {
    match host.entity(event.entity) {
        Some(entity) if is_dumb(&*host, entity) => Flow::Cancel,
        _ => Flow::Continue,
    }
}

/// `/spreadplayers` is about to move an entity: a no-AI movable mob stays
/// (`EntityTeleportEvent.SpreadPlayersCommand`).
pub(crate) fn on_spread_players_teleport(
    host: &mut dyn ServerHost,
    event: &mut SpreadPlayersTeleportEvent<'_>,
) -> Flow {
    match host.entity(event.entity) {
        Some(entity) if is_dumb(&*host, entity) => Flow::Cancel,
        _ => Flow::Continue,
    }
}

/// A cube mob is dying and about to split: a no-AI parent that carries the
/// flag records how many children to expect, so their joins can be recognised
/// and stamped (`ASEvents.split`). The event exposes no handle to the children
/// themselves, so the record is the only route to them.
pub(crate) fn on_mob_split(host: &mut dyn ServerHost, event: &mut MobSplitEvent<'_>) -> Flow {
    // The splitting body has left the level already: its last tick is the
    // only read of its no-AI and movable state.
    let Some(state) = cube_state(event.parent) else {
        return Flow::Continue;
    };
    if !split_propagates(state.no_ai, state.movable) || event.count == 0 {
        return Flow::Continue;
    }
    let mut pending = PENDING_SPLITS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    // A record that was never consumed must not tag an unrelated later join.
    if pending.len() >= 16 {
        pending.remove(0);
    }
    pending.push(PendingSplit {
        dimension: host.dimension().to_owned(),
        kind: event.kind.to_owned(),
        position: state.position,
        remaining: event.count,
    });
    Flow::Continue
}

/// An entity joined a level: a split child of a movable parent gets the flag
/// (upstream stamps the children themselves).
pub(crate) fn on_entity_join_level(
    host: &mut dyn ServerHost,
    event: &mut EntityJoinLevelEvent<'_>,
) -> Flow {
    if event.loaded_from_disk {
        return Flow::Continue;
    }
    let claimed = {
        let mut pending = PENDING_SPLITS
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        !pending.is_empty()
            && claims_split_child(&mut pending, event.dimension, event.kind, event.pos)
    };
    if claimed && let Some(entity) = host.entity(event.entity) {
        let _ = entity.add_tag(&mut *host, MOVABLE_TAG);
    }
    Flow::Continue
}

/// A placed spawner takes the stats its dropped item kept in
/// `minecraft:custom_data`.
pub(crate) fn on_placed_by(host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
    let Some(level) = host.level(host.dimension()) else {
        return;
    };
    let Some(block) = level.block(&*host, event.pos).map(|key| key.id(&*host)) else {
        return;
    };
    if block != SPAWNER {
        return;
    }
    let Some(patch) = event.stack.components() else {
        return;
    };
    let Some(Tag::Compound(custom)) = patch.as_nbt().get(&"minecraft:custom_data".into()) else {
        return;
    };
    let custom = custom.clone();
    let Some(entity) = host.block_entity(level, event.pos) else {
        return;
    };
    let mut data = entity.data(&*host).unwrap_or_default();
    let mut saved = Tag::Compound(data.clone());
    let stats = read_stats(&Tag::Compound(custom.clone()));
    write_stats(&mut saved, &stats);
    if let Some(delay) = int(&Tag::Compound(custom.clone()), DELAY) {
        set(&mut saved, DELAY, Tag::Int(delay));
    }
    if let Some(mob) = string(&Tag::Compound(custom), MOB) {
        set(&mut saved, MOB, Tag::String(mob.as_str().into()));
    }
    if let Tag::Compound(map) = saved {
        data = map;
    }
    let _ = entity.replace_data(host, data);
}

/// The block entity Part: creation data, ticking, and the tick itself.
pub(crate) struct SpawnerEntityPart;

#[mod_api::horizon_part]
impl BlockPart for SpawnerEntityPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for SpawnerEntityPart {
    fn block_entity(
        &self,
        _level: LevelSide,
        event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        if event.block != SPAWNER {
            return None;
        }
        Some(initial_data())
    }

    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        // Only our own block: the Part is also on the vanilla spawner (the bridge),
        // whose block entity is the game's, not a mod one.
        if event.block == SPAWNER {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let pos = event.pos;
        let mut saved = Tag::Compound(std::mem::take(&mut event.entity.nbt));
        let changed = tick(host, pos, &mut saved);
        if let Tag::Compound(nbt) = saved {
            event.entity.nbt = nbt;
        }
        if !changed {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }

    /// The contained mob's spawn egg drawn spinning inside the cage: the
    /// egg's own item model (the game's asset, resolved at runtime from the
    /// installed files), turned on the saved countdown as vanilla's spawner
    /// turns the contained mob. No entity model table is carried.
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        if event.block != SPAWNER {
            return;
        }
        let saved = Tag::Compound(event.entity.nbt.clone());
        let Some(mob) = string(&saved, MOB) else {
            return;
        };
        let Some(egg) = display_egg(&mob) else {
            return;
        };
        let Ok(egg) = Identifier::parse(&egg) else {
            return;
        };
        let Some(egg) = host.item_key(&egg) else {
            return;
        };
        let Some(stack) = ItemStack::new(egg, 1) else {
            return;
        };
        let stats = read_stats(&saved);
        let delay = spin_delay(int(&saved, DELAY), stats.min_delay, stats.max_delay);
        let speed = spin_degrees_per_tick(delay);
        let clock = event.draw.animation_time();
        let draw = &mut *event.draw;
        draw.push();
        // The cage's centre: the egg stands upright, tilted towards the
        // camera, turned about the block's vertical axis.
        draw.translate([0.5, 0.4, 0.5]);
        draw.spin(
            [0.0, 1.0, 0.0],
            [0.5, 0.4, 0.5],
            speed,
            spin_phase(clock, speed),
        );
        draw.rotate_about([1.0, 0.0, 0.0], -25.0, [0.0, 0.0, 0.0]);
        draw.scale([0.7, 0.7, 0.7]);
        draw.item(&stack, ItemDisplayContext::None, None, 0);
        draw.pop();
    }

    /// What a client gets of the spawner (`BlockEntity.getUpdateTag`): the
    /// whole saved compound, so the draw reads the contained mob and its
    /// delays. Without it a mod block entity sends no tag and the client's
    /// copy keeps only what `block_entity` made.
    fn block_entity_update_tag(
        &self,
        event: &mut BlockEntityUpdateTagEvent<'_>,
    ) -> Option<Compound> {
        Some(event.entity.nbt.clone())
    }
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

/// Declare the spawner: its block entity type and Part, and the block Part on
/// both our spawner and the vanilla one (the bridge).
pub(crate) fn declare(registrar: &mut dyn Registrar, context: &mod_api::RegistrationContext) {
    let ours = registrar.block_key(SPAWNER);
    registrar.block_part(ours, SpawnerPart);
    // The bridge: a vanilla spawner answers the same Part (its egg/modifier/bridge clicks).
    let vanilla = registrar.block_key(VANILLA_SPAWNER);
    registrar.block_part(vanilla, SpawnerPart);
    let item = registrar.item_key(SPAWNER);
    registrar.item_part(item, SpawnerItemPart);
    let kind = registrar
        .block_entity_type("spawner")
        .blocks(&["spawner"])
        .build();
    if let Err(error) = registrar.block_entity_part(&kind, SpawnerEntityPart) {
        context.refuse(&error.to_string());
    }
}

/// The spawner item's Part: its stat tooltip and the carried stats on placement.
pub(crate) struct SpawnerItemPart;

#[mod_api::horizon_part]
impl ItemPart for SpawnerItemPart {
    /// The item's own tooltip lines: the saved stats under Shift (or the
    /// hint), as upstream's `appendHoverText` adds them.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut mod_api::TooltipEvent<'_>) {
        on_spawner_tooltip(host, event);
    }

    fn on_block_placed_by(&self, host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
        on_placed_by(host, event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Change;

    #[test]
    fn stats_round_trip_through_the_block_entity_compound() {
        let stats = Stats {
            min_delay: 190,
            max_delay: 780,
            spawn_count: 6,
            no_ai: true,
            burning: true,
            initial_health: 0.9,
            ..Stats::default()
        };
        let mut nbt = Tag::Compound(Compound::new());
        write_stats(&mut nbt, &stats);
        assert_eq!(read_stats(&nbt), stats);
        assert_eq!(int(&nbt, "min_delay"), Some(190));
        assert_eq!(float(&nbt, "initial_health"), Some(0.9));
        assert_eq!(flag(&nbt, "no_ai"), Some(true));
        assert_eq!(flag(&nbt, "silent"), Some(false));
    }

    #[test]
    fn an_absent_stat_reads_vanillas_default() {
        let nbt = Tag::Compound(Compound::new());
        let stats = read_stats(&nbt);
        assert_eq!(stats, Stats::default());
        assert_eq!(stats.min_delay, 200);
        assert_eq!(stats.spawn_count, 4);
    }

    #[test]
    fn a_spawn_egg_names_its_mob() {
        // The suffix is the fallback; the entity_data component wins when present.
        assert_eq!(namespaced("zombie"), "minecraft:zombie");
        assert_eq!(namespaced("minecraft:pig"), "minecraft:pig");
        let mut map = Compound::new();
        map.insert("id".into(), Tag::String("creeper".into()));
        let data = Tag::Compound(map);
        assert_eq!(
            match data.get("id") {
                Some(Tag::String(id)) => namespaced(&id.to_string_lossy()),
                _ => String::new(),
            },
            "minecraft:creeper"
        );
    }

    #[test]
    fn a_blacklisted_spawn_egg_is_refused_on_a_spawner() {
        // ASEvents.handleUseItem: the blacklist tag names entity types, so the
        // gate reads the egg's mob, never the egg item's name or a fixed list.
        let blacklist = |kind: &str| kind == "minecraft:elder_guardian";
        assert_eq!(
            egg_gate(Some("minecraft:elder_guardian"), blacklist),
            EggGate::Refuse
        );
        assert_eq!(
            egg_gate(Some("minecraft:zombie"), blacklist),
            EggGate::Allow
        );
        // An egg whose entity_data names no mob is not refused by the gate.
        assert_eq!(egg_gate(None, |_| true), EggGate::Allow);
    }

    #[test]
    fn the_capturing_level_reads_the_enchantments_component() {
        let mut levels = Compound::new();
        levels.insert("apothic_spawners:capturing".into(), Tag::Int(3));
        levels.insert("minecraft:sharpness".into(), Tag::Int(5));
        let mut components = Compound::new();
        components.insert(
            "minecraft:enchantments".into(),
            Tag::Compound(levels.clone()),
        );
        assert_eq!(capturing_level(&Tag::Compound(components)), 3);
        // The pre-1.21.5 {levels: {...}} wrapper the codec still accepts.
        let mut wrapped = Compound::new();
        wrapped.insert("levels".into(), Tag::Compound(levels));
        let mut components = Compound::new();
        components.insert("minecraft:enchantments".into(), Tag::Compound(wrapped));
        assert_eq!(capturing_level(&Tag::Compound(components)), 3);
        // No enchantments: no capture.
        assert_eq!(capturing_level(&Tag::Compound(Compound::new())), 0);
    }

    #[test]
    fn a_carried_item_keeps_every_stat() {
        let mut nbt = Tag::Compound(Compound::new());
        write_stats(&mut nbt, &Stats::default());
        set(&mut nbt, DELAY, Tag::Int(7));
        set(&mut nbt, MOB, Tag::String("minecraft:skeleton".into()));
        let carried = carried_data(&nbt, false);
        let back = Tag::Compound(carried);
        assert_eq!(read_stats(&back), Stats::default());
        assert_eq!(int(&back, DELAY), Some(7));
        assert_eq!(string(&back, MOB).as_deref(), Some("minecraft:skeleton"));
    }

    #[test]
    fn an_empty_drop_clears_the_mob_and_countdown_but_keeps_the_stats() {
        // ApothSpawnerBlock.getDrops with `Spawners Drop Empty`: the contained
        // entity is cleared (nextSpawnData null, spawnPotentials empty,
        // spawnDelay 0) while the tile's stats are still saved.
        let mut nbt = Tag::Compound(Compound::new());
        write_stats(
            &mut nbt,
            &Stats {
                min_delay: 300,
                ..Stats::default()
            },
        );
        set(&mut nbt, DELAY, Tag::Int(1200));
        set(&mut nbt, MOB, Tag::String("minecraft:zombie".into()));
        let empty = Tag::Compound(carried_data(&nbt, true));
        assert_eq!(string(&empty, MOB), None);
        assert_eq!(int(&empty, DELAY), Some(0));
        assert_eq!(read_stats(&empty).min_delay, 300);
        // Without the option the mob and the countdown travel.
        let kept = Tag::Compound(carried_data(&nbt, false));
        assert_eq!(string(&kept, MOB).as_deref(), Some("minecraft:zombie"));
        assert_eq!(int(&kept, DELAY), Some(1200));
        assert_eq!(read_stats(&kept).min_delay, 300);
    }

    #[test]
    fn a_vanilla_spawners_saved_data_decodes_onto_our_stats() {
        // BaseSpawner stores the short keys; SpawnData nests the entity's id.
        let mut entity = Compound::new();
        entity.insert("id".into(), Tag::String("zombie".into()));
        let mut spawn = Compound::new();
        spawn.insert("entity".into(), Tag::Compound(entity));
        let mut map = Compound::new();
        map.insert("SpawnData".into(), Tag::Compound(spawn));
        map.insert("MinSpawnDelay".into(), Tag::Short(300));
        map.insert("MaxSpawnDelay".into(), Tag::Short(900));
        map.insert("SpawnCount".into(), Tag::Short(3));
        map.insert("MaxNearbyEntities".into(), Tag::Short(8));
        map.insert("RequiredPlayerRange".into(), Tag::Short(24));
        map.insert("SpawnRange".into(), Tag::Short(5));
        map.insert("Delay".into(), Tag::Short(42));
        let saved = decode_vanilla_spawner(&Tag::Compound(map));
        assert_eq!(saved.mob.as_deref(), Some("minecraft:zombie"));
        assert_eq!(saved.stats.min_delay, 300);
        assert_eq!(saved.stats.max_delay, 900);
        assert_eq!(saved.stats.spawn_count, 3);
        assert_eq!(saved.stats.max_nearby, 8);
        assert_eq!(saved.stats.player_range, 24);
        assert_eq!(saved.stats.spawn_range, 5);
        assert_eq!(saved.delay, 42);
        // A bare spawner reads vanilla defaults and names no mob.
        let empty = decode_vanilla_spawner(&Tag::Compound(Compound::new()));
        assert_eq!(
            empty,
            VanillaSpawner {
                mob: None,
                stats: Stats::default(),
                delay: 0,
            }
        );
    }

    #[test]
    fn a_vanilla_spawner_in_a_blast_is_armed_on_conversion() {
        // Upstream replaces the vanilla spawner's block entity, so a vanilla
        // spawner caught in a blast goes unstable and detonates. The bridge
        // converts it in place: the vanilla settings become our stats and the
        // 60-tick countdown starts.
        let mut entity = Compound::new();
        entity.insert("id".into(), Tag::String("zombie".into()));
        let mut spawn = Compound::new();
        spawn.insert("entity".into(), Tag::Compound(entity));
        let mut map = Compound::new();
        map.insert("SpawnData".into(), Tag::Compound(spawn));
        map.insert("MinSpawnDelay".into(), Tag::Short(300));
        map.insert("MaxSpawnDelay".into(), Tag::Short(900));
        map.insert("SpawnCount".into(), Tag::Short(3));
        map.insert("MaxNearbyEntities".into(), Tag::Short(8));
        map.insert("RequiredPlayerRange".into(), Tag::Short(24));
        map.insert("SpawnRange".into(), Tag::Short(5));
        map.insert("Delay".into(), Tag::Short(1200));
        let armed = Tag::Compound(armed_from_vanilla(&Tag::Compound(map)));
        assert_eq!(
            read_stats(&armed),
            Stats {
                min_delay: 300,
                max_delay: 900,
                spawn_count: 3,
                max_nearby: 8,
                player_range: 24,
                spawn_range: 5,
                ..Stats::default()
            }
        );
        assert_eq!(int(&armed, DELAY), Some(1200));
        assert_eq!(string(&armed, MOB).as_deref(), Some("minecraft:zombie"));
        // Armed, then exactly the sixty-one counting ticks to the detonation.
        assert_eq!(
            int(&armed, UNSTABLE),
            Some(crate::runtime::INSTABILITY_TICKS)
        );
        let mut ticks = int(&armed, UNSTABLE).unwrap_or(STABLE);
        let mut counting = 0;
        while ticks != ARMED {
            let (next, _) = crate::runtime::unstable_tick(ticks);
            ticks = next;
            counting += 1;
        }
        assert_eq!(counting, 61, "60 decrements (60 -> 0) then 0 -> armed");
    }

    #[test]
    fn the_modifier_table_reads_through_the_item_id() {
        let mut stats = Stats::default();
        assert!(apply(
            &mut stats,
            change_for("minecraft:sugar", None).unwrap()
        ));
        assert_eq!(stats.min_delay, 190);
        assert_eq!(change_for("minecraft:stick", None), None);
        assert_eq!(
            change_for("minecraft:sugar", Some("minecraft:quartz")),
            Some(Change::MinDelay(10))
        );
    }
}
