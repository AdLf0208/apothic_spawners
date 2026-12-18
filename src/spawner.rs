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

use mod_api::{
    self, BlockDropsEvent, BlockEntityEvent, BlockEntityPart, BlockEntityTickEvent,
    BlockEntityTickReply, BlockEntityTicksEvent, BlockPart, BlockUpdateFlags, Compound,
    ExplosionDetonateEvent, ExplosionInteraction, ExplosionSettings, Flow, Hand, Host,
    HostTransaction, InteractionResult, ItemPart, ItemPlace, ItemResource, ItemStack, LevelHost,
    LevelRef, LevelSide, OnBlockPlacedByEvent, OnDestroyedByPlayerEvent, RandomSource, Registrar,
    ServerHost, SpawnReason, Tag, UseItemOnEvent,
};

use crate::runtime::{
    ARMED, DEFAULT_MAX_DELAY, DEFAULT_MAX_NEARBY, DEFAULT_MIN_DELAY, DEFAULT_PLAYER_RANGE,
    DEFAULT_SPAWN_COUNT, DEFAULT_SPAWN_RANGE, STABLE, Stats, activated, apply, change_for,
    health_for, in_spawn_area, next_delay,
};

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

/// Detonations armed by a block entity tick, finished at `level_tick_post`:
/// the ticking entity is out of the world and must not be removed under its
/// own tick's borrow. Keyed by dimension id and position.
static ARMED_SPAWNERS: Mutex<Vec<(String, [i32; 3])>> = Mutex::new(Vec::new());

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

/// `Identifier.parse`: a bare path takes the `minecraft` namespace.
fn namespaced(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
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

/// The saved data our spawner item carries: every stat plus the mob and delay.
fn carried_data(nbt: &Tag) -> Compound {
    let mut out = Compound::new();
    let stats = read_stats(nbt);
    let mut tag = Tag::Compound(out.clone());
    write_stats(&mut tag, &stats);
    if let Tag::Compound(map) = &tag {
        out = map.clone();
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

/// An explosion about to break blocks: every Apothic Spawner in its blast is
/// spared and begins (or keeps) its countdown, as upstream's
/// `ApothSpawnerBlock.onBlockExploded` does by not removing the block. The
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
        if block == VANILLA_SPAWNER {
            return convert_vanilla(host, level, click.pos, click.player, click.hand, stack);
        }
        if block != SPAWNER {
            return None;
        }
        if stack.item().id(&*host).ends_with("_spawn_egg") {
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
    fn on_destroyed_by_player(
        &self,
        host: &mut dyn ServerHost,
        event: &mut OnDestroyedByPlayerEvent<'_>,
    ) -> Option<bool> {
        let level = host.level(host.dimension())?;
        let block = level.block(&*host, event.pos).map(|key| key.id(&*host))?;
        if block != VANILLA_SPAWNER {
            return None;
        }
        let tool = event.tool?;
        if silk_touch_level(tool) <= 0 {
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
        let stack = with_custom_data(stack, carried_data(&carried));
        let centre = [
            f64::from(event.pos[0]) + 0.5,
            f64::from(event.pos[1]) + 0.5,
            f64::from(event.pos[2]) + 0.5,
        ];
        let _ = level.spawn_item(host, centre[0], centre[1], centre[2], stack, 10);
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
/// dropped item; without silk touch our spawner drops nothing, as vanilla's
/// spawner does.
pub(crate) fn on_block_drops(level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
    let Some(block) = level.state_block(event.state) else {
        return Flow::Continue;
    };
    if block != SPAWNER {
        return Flow::Continue;
    }
    let silk = event.tool.is_some_and(|tool| silk_touch_level(tool) > 0);
    if !silk {
        event.drops.clear();
        return Flow::Continue;
    }
    let data = event
        .block_entity
        .and_then(|entity| level.block_entity_data(entity));
    let Some(data) = data else {
        return Flow::Continue;
    };
    let carried = carried_data(&Tag::Compound(data));
    for drop in event.drops.iter_mut() {
        drop.stack = with_custom_data(drop.stack.clone(), carried.clone());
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

/// The spawner item's Part: restore the carried stats on placement.
pub(crate) struct SpawnerItemPart;

#[mod_api::horizon_part]
impl ItemPart for SpawnerItemPart {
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
    fn a_carried_item_keeps_every_stat() {
        let mut nbt = Tag::Compound(Compound::new());
        write_stats(&mut nbt, &Stats::default());
        set(&mut nbt, DELAY, Tag::Int(7));
        set(&mut nbt, MOB, Tag::String("minecraft:skeleton".into()));
        let carried = carried_data(&nbt);
        let back = Tag::Compound(carried);
        assert_eq!(read_stats(&back), Stats::default());
        assert_eq!(int(&back, DELAY), Some(7));
        assert_eq!(string(&back, MOB).as_deref(), Some("minecraft:skeleton"));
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
