// Apothic Spawners for Horizon — pure logic for the configurable spawner.
//
// Ported from Apothic Spawners 2.0.1
// (Shadows-of-Fire/Apothic-Spawners, MIT, commit
// `a5401df4a80b833b297c398f88a5718bdd47c02a`). Upstream source was read for
// behaviour only; this is a clean-room Rust rewrite.
//
// Upstream replaces vanilla's spawner block entity and item, so every
// `minecraft:spawner` gains stats and modifiers. Horizon content mods cannot
// replace a vanilla block, so this port adds `apothic_spawners:spawner`: a
// spawner with the same model and the same stats, plus a right-click bridge
// that converts a vanilla spawner (see notes.md).

pub const SPAWNER: &str = "apothic_spawners:spawner";
pub const VANILLA_SPAWNER: &str = "minecraft:spawner";

/// `BaseSpawner`'s defaults (`SpawnerBlockEntity`).
pub const DEFAULT_MIN_DELAY: i32 = 200;
pub const DEFAULT_MAX_DELAY: i32 = 800;
pub const DEFAULT_SPAWN_COUNT: i32 = 4;
pub const DEFAULT_MAX_NEARBY: i32 = 6;
pub const DEFAULT_PLAYER_RANGE: i32 = 16;
pub const DEFAULT_SPAWN_RANGE: i32 = 4;

/// The bounds upstream's modifiers clamp to (`ASRecipeProvider`).
pub const MIN_DELAY_FLOOR: i32 = 20;
pub const MIN_DELAY_CEIL: i32 = 1600;
pub const MAX_DELAY_FLOOR: i32 = 20;
pub const MAX_DELAY_CEIL: i32 = 1600;
pub const SPAWN_COUNT_FLOOR: i32 = 1;
pub const SPAWN_COUNT_CEIL: i32 = 16;
pub const MAX_NEARBY_FLOOR: i32 = 1;
pub const MAX_NEARBY_CEIL: i32 = 32;
pub const PLAYER_RANGE_FLOOR: i32 = 1;
pub const PLAYER_RANGE_CEIL: i32 = 48;
pub const SPAWN_RANGE_FLOOR: i32 = 1;
pub const SPAWN_RANGE_CEIL: i32 = 32;
pub const HEALTH_FLOOR: f32 = 0.2;
pub const HEALTH_CEIL: f32 = 1.0;
pub const ECHOING_CEIL: i32 = 3;

/// One spawner's stats, as the block entity stores them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub min_delay: i32,
    pub max_delay: i32,
    pub spawn_count: i32,
    pub max_nearby: i32,
    pub player_range: i32,
    pub spawn_range: i32,
    pub initial_health: f32,
    pub echoing: i32,
    pub ignore_players: bool,
    pub ignore_conditions: bool,
    pub redstone_control: bool,
    pub ignore_light: bool,
    pub no_ai: bool,
    pub silent: bool,
    pub youthful: bool,
    pub burning: bool,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            min_delay: DEFAULT_MIN_DELAY,
            max_delay: DEFAULT_MAX_DELAY,
            spawn_count: DEFAULT_SPAWN_COUNT,
            max_nearby: DEFAULT_MAX_NEARBY,
            player_range: DEFAULT_PLAYER_RANGE,
            spawn_range: DEFAULT_SPAWN_RANGE,
            initial_health: 1.0,
            echoing: 0,
            ignore_players: false,
            ignore_conditions: false,
            redstone_control: false,
            ignore_light: false,
            no_ai: false,
            silent: false,
            youthful: false,
            burning: false,
        }
    }
}

/// A stat change a modifier item applies (`StatModifier`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    MinDelay(i32),
    MaxDelay(i32),
    SpawnCount(i32),
    MaxNearby(i32),
    PlayerRange(i32),
    SpawnRange(i32),
    InitialHealth(f32),
    Echoing(i32),
    IgnorePlayers(bool),
    IgnoreConditions(bool),
    RedstoneControl(bool),
    IgnoreLight(bool),
    NoAi(bool),
    Silent(bool),
    Youthful(bool),
    Burning(bool),
}

fn clamp_int(value: i32, floor: i32, ceiling: i32) -> i32 {
    value.clamp(floor, ceiling)
}

fn clamp_float(value: f32, floor: f32, ceiling: f32) -> f32 {
    value.clamp(floor, ceiling)
}

/// Apply one modifier, clamped as upstream clamps it; true when the value
/// changed. A `SET`-mode boolean that already holds its value changes nothing.
pub fn apply(stats: &mut Stats, change: Change) -> bool {
    let before = *stats;
    match change {
        Change::MinDelay(value) => {
            stats.min_delay = clamp_int(
                stats.min_delay.saturating_add(value),
                MIN_DELAY_FLOOR,
                MIN_DELAY_CEIL,
            );
        }
        Change::MaxDelay(value) => {
            stats.max_delay = clamp_int(
                stats.max_delay.saturating_add(value),
                MAX_DELAY_FLOOR,
                MAX_DELAY_CEIL,
            );
        }
        Change::SpawnCount(value) => {
            stats.spawn_count = clamp_int(
                stats.spawn_count.saturating_add(value),
                SPAWN_COUNT_FLOOR,
                SPAWN_COUNT_CEIL,
            );
        }
        Change::MaxNearby(value) => {
            stats.max_nearby = clamp_int(
                stats.max_nearby.saturating_add(value),
                MAX_NEARBY_FLOOR,
                MAX_NEARBY_CEIL,
            );
        }
        Change::PlayerRange(value) => {
            stats.player_range = clamp_int(
                stats.player_range.saturating_add(value),
                PLAYER_RANGE_FLOOR,
                PLAYER_RANGE_CEIL,
            );
        }
        Change::SpawnRange(value) => {
            stats.spawn_range = clamp_int(
                stats.spawn_range.saturating_add(value),
                SPAWN_RANGE_FLOOR,
                SPAWN_RANGE_CEIL,
            );
        }
        Change::InitialHealth(value) => {
            stats.initial_health =
                clamp_float(stats.initial_health + value, HEALTH_FLOOR, HEALTH_CEIL);
        }
        Change::Echoing(value) => {
            stats.echoing = clamp_int(stats.echoing.saturating_add(value), 0, ECHOING_CEIL);
        }
        Change::IgnorePlayers(value) => stats.ignore_players = value,
        Change::IgnoreConditions(value) => stats.ignore_conditions = value,
        Change::RedstoneControl(value) => stats.redstone_control = value,
        Change::IgnoreLight(value) => stats.ignore_light = value,
        Change::NoAi(value) => stats.no_ai = value,
        Change::Silent(value) => stats.silent = value,
        Change::Youthful(value) => stats.youthful = value,
        Change::Burning(value) => stats.burning = value,
    }
    *stats != before
}

/// Whether the offhand is the inverse modifier's catalyst: a quartz held in
/// the offhand turns every forward modifier into its inverse
/// (`ASRecipeProvider.addInverse`).
pub fn is_inverse(offhand: Option<&str>) -> bool {
    offhand == Some("minecraft:quartz")
}

/// Whether `item` is wool (`ItemTags.WOOL`): the silent modifier's main hand.
fn is_wool(item: &str) -> bool {
    item.strip_prefix("minecraft:")
        .is_some_and(|name| name.ends_with("_wool"))
}

/// What a modifier recipe's mainhand slot accepts.
#[derive(Clone, Copy)]
enum Ingredient {
    Item(&'static str),
    /// `ItemTags.WOOL`: any `minecraft:*_wool`.
    Wool,
}

/// One row of upstream's modifier table (`ASRecipeProvider`): the mainhand
/// ingredient, the stat it changes, both directions' changes and the bounds
/// each recipe declares. A bound is the number its recipe JSON carries,
/// formatted like that stat's value (a number, a percentage, a level numeral).
struct ModifierRow {
    ingredient: Ingredient,
    /// The stat's lang key (`stat.apothic_spawners.<id>`).
    stat: &'static str,
    forward: Change,
    inverse: Change,
    forward_bounds: (Option<f64>, Option<f64>),
    inverse_bounds: (Option<f64>, Option<f64>),
}

/// The modifier table of upstream `ASRecipeProvider` (re-read from the pack jar's
/// `recipe/spawner_modifiers/`): each mainhand item, the change it applies, and
/// the inverse recipe with quartz in the offhand.
#[rustfmt::skip]
const MODIFIERS: &[ModifierRow] = &[
    ModifierRow { ingredient: Ingredient::Item("minecraft:sugar"), stat: "stat.apothic_spawners.min_delay",
        forward: Change::MinDelay(-10), inverse: Change::MinDelay(10),
        forward_bounds: (Some(20.0), None), inverse_bounds: (None, Some(1600.0)) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:clock"), stat: "stat.apothic_spawners.max_delay",
        forward: Change::MaxDelay(-20), inverse: Change::MaxDelay(20),
        forward_bounds: (Some(20.0), None), inverse_bounds: (None, Some(1600.0)) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:fermented_spider_eye"), stat: "stat.apothic_spawners.spawn_count",
        forward: Change::SpawnCount(2), inverse: Change::SpawnCount(-2),
        forward_bounds: (None, Some(16.0)), inverse_bounds: (Some(1.0), None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:ghast_tear"), stat: "stat.apothic_spawners.max_nearby_entities",
        forward: Change::MaxNearby(2), inverse: Change::MaxNearby(-2),
        forward_bounds: (None, Some(32.0)), inverse_bounds: (Some(1.0), None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:prismarine_crystals"), stat: "stat.apothic_spawners.req_player_range",
        forward: Change::PlayerRange(4), inverse: Change::PlayerRange(-4),
        forward_bounds: (None, Some(48.0)), inverse_bounds: (Some(1.0), None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:piston"), stat: "stat.apothic_spawners.spawn_range",
        forward: Change::SpawnRange(2), inverse: Change::SpawnRange(-2),
        forward_bounds: (None, Some(32.0)), inverse_bounds: (Some(1.0), None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:pointed_dripstone"), stat: "stat.apothic_spawners.initial_health",
        forward: Change::InitialHealth(-0.05), inverse: Change::InitialHealth(0.05),
        forward_bounds: (Some(0.2), None), inverse_bounds: (None, Some(1.0)) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:echo_shard"), stat: "stat.apothic_spawners.echoing",
        forward: Change::Echoing(1), inverse: Change::Echoing(-1),
        forward_bounds: (None, Some(3.0)), inverse_bounds: (Some(0.0), None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:nether_star"), stat: "stat.apothic_spawners.ignore_players",
        forward: Change::IgnorePlayers(true), inverse: Change::IgnorePlayers(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:conduit"), stat: "stat.apothic_spawners.ignore_conditions",
        forward: Change::IgnoreConditions(true), inverse: Change::IgnoreConditions(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:comparator"), stat: "stat.apothic_spawners.redstone_control",
        forward: Change::RedstoneControl(true), inverse: Change::RedstoneControl(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:soul_lantern"), stat: "stat.apothic_spawners.ignore_light",
        forward: Change::IgnoreLight(true), inverse: Change::IgnoreLight(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:chorus_fruit"), stat: "stat.apothic_spawners.no_ai",
        forward: Change::NoAi(true), inverse: Change::NoAi(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:golden_dandelion"), stat: "stat.apothic_spawners.youthful",
        forward: Change::Youthful(true), inverse: Change::Youthful(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
    ModifierRow { ingredient: Ingredient::Item("minecraft:campfire"), stat: "stat.apothic_spawners.burning",
        forward: Change::Burning(true), inverse: Change::Burning(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
    ModifierRow { ingredient: Ingredient::Wool, stat: "stat.apothic_spawners.silent",
        forward: Change::Silent(true), inverse: Change::Silent(false),
        forward_bounds: (None, None), inverse_bounds: (None, None) },
];

/// The table row of a mainhand item, wool matching any `minecraft:*_wool`.
fn modifier_row(item: &str) -> Option<&'static ModifierRow> {
    MODIFIERS.iter().find(|row| match row.ingredient {
        Ingredient::Item(id) => id == item,
        Ingredient::Wool => is_wool(item),
    })
}

/// The stat change `main` applies, or the inverse when the offhand is quartz.
/// Mirrors `ASRecipeProvider`'s recipe table. `None` when the item is not a
/// modifier.
pub fn change_for(main: &str, offhand: Option<&str>) -> Option<Change> {
    let row = modifier_row(main)?;
    Some(if is_inverse(offhand) {
        row.inverse
    } else {
        row.forward
    })
}

/// The delay a fresh spawner draws: `min + rand[0, max - min)` as
/// `BaseSpawner.delay` does. When the bounds are equal the minimum is used.
pub fn spawn_delay(min: i32, max: i32, roll: i32) -> i32 {
    if max <= min {
        min
    } else {
        min.saturating_add(roll.rem_euclid(max - min))
    }
}

/// One tick of the countdown. `roll` is only drawn when a new delay is
/// needed. Returns the delay to store and whether a spawn is due now.
pub fn next_delay(delay: i32, min: i32, max: i32, roll: i32) -> (i32, bool) {
    if delay < 0 {
        return (spawn_delay(min, max, roll), false);
    }
    if delay > 0 {
        return (delay - 1, false);
    }
    (spawn_delay(min, max, roll), true)
}

/// Whether the spawner may run this tick: a player in range unless it
/// ignores players, and redstone power when it requires it.
pub fn activated(
    ignore_players: bool,
    player_near: bool,
    redstone_control: bool,
    powered: bool,
) -> bool {
    let players = ignore_players || player_near;
    players && (!redstone_control || powered)
}

/// Whether `pos` lies in the spawn box: `spawn_range` blocks out on each
/// horizontal axis and one block down/up from the spawner.
pub fn in_spawn_area(center: [i32; 3], pos: [i32; 3], range: i32) -> bool {
    let range = range.max(0);
    (pos[0] - center[0]).abs() <= range
        && (pos[2] - center[2]).abs() <= range
        && (pos[1] - center[1]).abs() <= 1
}

/// The health a spawned mob starts with, as a fraction of its maximum.
pub fn health_for(max_health: f32, percent: f32) -> f32 {
    (max_health * clamp_float(percent, HEALTH_FLOOR, HEALTH_CEIL)).max(0.0)
}

// ---------------------------------------------------------------------------
// The config file: what upstream reads from apotheosis/apothic_spawners.cfg
// ---------------------------------------------------------------------------

/// The mod id: the config's owner and the first part of its file path.
pub const MOD_ID: &str = "apothic_spawners";

/// The config file. Upstream reads `config/apotheosis/apothic_spawners.cfg`;
/// the pin binds a mod's config files to its own folder (`<mod_id>/…`), so the
/// same file name and format live under ours.
pub const CONFIG_FILE: &str = "apothic_spawners/apothic_spawners.cfg";

/// The text written to a fresh config file: upstream's keys, sections and
/// defaults in Placebo's `Configuration` format.
pub const DEFAULT_CONFIG_TEXT: &str = "\
# Apotheosis Spawner Module Configuration

[general]
    # The level of silk touch needed to harvest a spawner. Set to -1 to disable, 0 to always drop.
    Spawner Silk Level = 1
    # The durability damage dealt to an item that silk touches a spawner.
    Spawner Silk Damage = 100
    # If spawners should clear their contained entity when broken.
    Spawners Drop Empty = false
    # The time, in ticks, that spawner-spawned mobs will be prevented from despawning for after they have spawned.
    Entity Despawn Delay = 600
";

/// Upstream's `ASConfig`: the four spawner-module settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ASConfig {
    /// `Spawner Silk Level` (-1..127): the silk-touch level needed to harvest
    /// a spawner; -1 disables the drop, 0 always drops.
    pub spawner_silk_level: i32,
    /// `Spawner Silk Damage` (0..100000): the durability a silk harvest costs.
    pub spawner_silk_damage: i32,
    /// `Spawners Drop Empty`: a dropped spawner clears its contained entity.
    pub spawners_drop_empty: bool,
    /// `Entity Despawn Delay` (0..24000): ticks a spawner-spawned mob is kept
    /// from despawning.
    pub entity_despawn_delay: i32,
}

impl Default for ASConfig {
    fn default() -> Self {
        Self {
            spawner_silk_level: 1,
            spawner_silk_damage: 100,
            spawners_drop_empty: false,
            entity_despawn_delay: 600,
        }
    }
}

/// Parse the config text: Placebo's `Configuration` lines (`[section]`,
/// `Key = value`, `#` comments) as upstream's `ASConfig.load` reads them.
/// Each value is clamped to its key's declared range; a key that is missing,
/// unreadable or outside `[general]` keeps its default.
pub fn parse_config(text: &str) -> ASConfig {
    let mut config = ASConfig::default();
    let mut section = "";
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            section = line
                .strip_prefix('[')
                .and_then(|rest| rest.split_once(']'))
                .map(|(name, _)| name.trim())
                .unwrap_or("");
            continue;
        }
        if section != "general" {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.split('#').next().unwrap_or(value).trim();
        match key.trim() {
            "Spawner Silk Level" => {
                if let Ok(level) = value.parse() {
                    config.spawner_silk_level = level;
                }
            }
            "Spawner Silk Damage" => {
                if let Ok(damage) = value.parse() {
                    config.spawner_silk_damage = damage;
                }
            }
            "Spawners Drop Empty" => {
                if let Ok(empty) = value.to_ascii_lowercase().parse() {
                    config.spawners_drop_empty = empty;
                }
            }
            "Entity Despawn Delay" => {
                if let Ok(delay) = value.parse() {
                    config.entity_despawn_delay = delay;
                }
            }
            _ => {}
        }
    }
    // getInt/getBoolean clamp to each key's declared range.
    config.spawner_silk_level = config.spawner_silk_level.clamp(-1, 127);
    config.spawner_silk_damage = config.spawner_silk_damage.clamp(0, 100_000);
    config.entity_despawn_delay = config.entity_despawn_delay.clamp(0, 24_000);
    config
}

/// Whether a break with `tool_silk` levels of silk touch harvests the
/// spawner: `ApothSpawnerBlock.getDrops` drops while the level is not disabled
/// (-1) and the tool's silk-touch level reaches the configured one.
pub fn harvests_spawner(silk_level: i32, tool_silk: i32) -> bool {
    silk_level != -1 && tool_silk >= silk_level
}

/// The durability beyond vanilla's own one point that a silk harvest costs
/// (`ApothSpawnerBlock.playerDestroy`: `hurtAndBreak(spawnerSilkDamage - 1)`,
/// only when the configured damage is above 1).
pub fn extra_silk_damage(silk_damage: i32) -> i32 {
    silk_damage.saturating_sub(1).max(0)
}

/// The whole durability a silk harvest of a vanilla spawner costs when the
/// break is replaced (the bridge): vanilla's own point plus the extra.
pub fn silk_damage(silk_damage: i32) -> i32 {
    extra_silk_damage(silk_damage) + 1
}

/// The tag a spawner-spawned mob carries, so a later despawn check knows its
/// origin (vanilla's `Mob.getSpawnType` is not saved).
pub const SPAWNER_SPAWNED_TAG: &str = "apothic_spawners.spawner_spawned";

/// Whether a despawn check is denied: upstream keeps a spawner-spawned mob
/// while `Entity Despawn Delay` has not elapsed
/// (`ASConfig.entityDespawnDelay >= mob.tickCount`).
pub fn despawn_denied(delay: i32, tick_count: i32, spawner_spawned: bool) -> bool {
    spawner_spawned && delay >= tick_count
}

// ---------------------------------------------------------------------------
// Echoing: a spawner-spawned mob drops extra loot and experience
// ---------------------------------------------------------------------------

/// The tag prefix that carries a spawner's echoing level on the mobs it made.
/// Upstream keeps the level in the mob's persistent data under the stat's own
/// id (`apothic_spawners:echoing`); a tag is what the pin lets a spawn edit
/// (`UnspawnedMobEdits` has no persistent-data write) and it is saved with the
/// mob exactly as persistent data is.
pub const ECHOING_TAG_PREFIX: &str = "apothic_spawners.echoing.";

/// The tag a mob spawned by a spawner with `level` echoing carries.
pub fn echoing_tag(level: i32) -> String {
    format!("{ECHOING_TAG_PREFIX}{level}")
}

/// The echoing level a mob's tags carry (upstream's persistent-data read in
/// `ASEvents.handleEchoing`/`handleEchoingXp`): the highest well-formed level
/// tag, 0 when none.
pub fn echoing_level(tags: impl IntoIterator<Item = impl AsRef<str>>) -> i32 {
    let mut highest = 0;
    for tag in tags {
        let Some(level) = tag.as_ref().strip_prefix(ECHOING_TAG_PREFIX) else {
            continue;
        };
        if let Ok(level) = level.parse::<i32>() {
            highest = highest.max(level);
        }
    }
    highest
}

/// How many times the mob's loot table is rolled again
/// (`ASEvents.handleEchoing` re-runs the roll once per level).
pub fn echoing_rolls(level: i32) -> u32 {
    u32::try_from(level).unwrap_or(0)
}

/// The experience after echoing (`ASEvents.handleEchoingXp`:
/// `droppedExperience * (1 + levels)`); saturating rather than Java's wrapping
/// int, as the game's amounts are small.
pub fn echoed_experience(amount: i32, level: i32) -> i32 {
    amount.saturating_mul(level.saturating_add(1))
}

// ---------------------------------------------------------------------------
// The "movable" no-AI mob: it travels on its own input and refuses teleports
// ---------------------------------------------------------------------------

/// The flag upstream stamps on the no-AI mobs its spawner makes
/// (`apotheosis:movable` in the mob's persistent data, `ApothSpawnerTile`).
/// It is carried as an entity tag: the pin's spawn edits have no persistent-data
/// write, and a tag is saved with the mob exactly as persistent data is (the
/// same substitution as the echoing level).
pub const MOVABLE_TAG: &str = "apotheosis.movable";

/// Whether an entity's tags carry the movable flag
/// (`getPersistentData().getBooleanOr("apotheosis:movable", false)`).
pub fn movable(tags: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    tags.into_iter().any(|tag| {
        let tag: &str = tag.as_ref();
        tag == MOVABLE_TAG
    })
}

/// Whether a teleport of this entity is refused. The flag is stamped only on
/// the no-AI mobs a spawner makes, so the refusal is scoped to a no-AI mob
/// carrying it: a tagged AI mob (or a non-mob, which has no no-AI state) is
/// not refused. Upstream 2.0.1's `ASEvents.dumbMobsCantTeleport` tests the
/// flag alone; the scoping is this campaign's ruling (recorded in notes.md).
pub fn refuses_teleport(no_ai: bool, movable: bool) -> bool {
    no_ai && movable
}

/// The species whose vanilla `SpawnPlacements` predicate is the light-based
/// `Monster.checkMonsterSpawnRules` (`crates/horizon-client/src/mobs/spawn_rules.rs:622-640`
/// at `ee172b7`), used by a spawner (`Reason::Spawner`) to gate a spawn on
/// darkness.
pub fn is_light_rule_monster(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:bogged"
            | "minecraft:cave_spider"
            | "minecraft:creeper"
            | "minecraft:enderman"
            | "minecraft:evoker"
            | "minecraft:giant"
            | "minecraft:illusioner"
            | "minecraft:ravager"
            | "minecraft:skeleton"
            | "minecraft:spider"
            | "minecraft:vex"
            | "minecraft:vindicator"
            | "minecraft:warden"
            | "minecraft:witch"
            | "minecraft:wither"
            | "minecraft:wither_skeleton"
            | "minecraft:zombie"
            | "minecraft:zombie_horse"
            | "minecraft:zombie_villager"
            | "minecraft:creaking"
    )
}

/// `Monster.isDarkEnoughToSpawn` (`spawn_rules.rs:315-338`): `sky_roll` is the
/// level random's `next_int_bound(32)` draw and `light_threshold` is a sample
/// of the dimension's `monster_spawn_light_level` uniform range.
#[expect(clippy::too_many_arguments, reason = "vanilla's seven light inputs")]
pub fn dark_enough(
    sky: i32,
    block: i32,
    sky_darken: i32,
    thundering: bool,
    block_light_limit: i32,
    light_threshold: i32,
    sky_roll: i32,
) -> bool {
    if sky > sky_roll {
        return false;
    }
    if block_light_limit < 15 && block > block_light_limit {
        return false;
    }
    let darken = if thundering { 10 } else { sky_darken };
    block.max(sky - darken) <= light_threshold
}

/// Whether the spawner's stats let a candidate past the spawn-condition check
/// (`ApothSpawnerTile.checkSpawnPositionSpawner` / `checkSpawnRules`):
/// `ignore_conditions` bypasses every condition, `ignore_light` bypasses the
/// light rule alone, and species outside the light-rule table have no check.
pub fn passes_spawn_conditions(
    kind: &str,
    ignore_conditions: bool,
    ignore_light: bool,
    dark: bool,
) -> bool {
    ignore_conditions || ignore_light || !is_light_rule_monster(kind) || dark
}

/// How far from a splitting parent its children may join: a cube's half width
/// (the largest is the size-4 slime, 2.08 blocks wide) plus the half-block
/// vertical offset and a block of slack.
pub const SPLIT_CHILD_REACH: f64 = 3.0;

/// A split whose children have not all joined yet: what `mob_split` recorded
/// of the parent, so a child's join can be recognised as one of them.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingSplit {
    pub dimension: String,
    pub kind: String,
    pub position: [f64; 3],
    pub remaining: u32,
}

/// Upstream's `split` propagation: only a no-AI parent carrying the flag
/// passes it to its children.
pub fn split_propagates(no_ai: bool, movable: bool) -> bool {
    no_ai && movable
}

/// The pending split a joining child belongs to: same dimension and kind, its
/// position within [`SPLIT_CHILD_REACH`] of the parent's. Consumes one child
/// from that record (dropped when its last child joined) and answers whether
/// the join is one.
pub fn claims_split_child(
    pending: &mut Vec<PendingSplit>,
    dimension: &str,
    kind: &str,
    position: [f64; 3],
) -> bool {
    let Some(index) = pending.iter().position(|record| {
        record.dimension == dimension
            && record.kind == kind
            && (record.position[0] - position[0]).abs() <= SPLIT_CHILD_REACH
            && (record.position[1] - position[1]).abs() <= SPLIT_CHILD_REACH
            && (record.position[2] - position[2]).abs() <= SPLIT_CHILD_REACH
    }) else {
        return false;
    };
    let record = &mut pending[index];
    record.remaining = record.remaining.saturating_sub(1);
    if record.remaining == 0 {
        pending.remove(index);
    }
    true
}

// ---------------------------------------------------------------------------
// Instability: a spawner blown up becomes unstable, counts down, then detonates
// ---------------------------------------------------------------------------

/// `ApothSpawnerTile.INSTABILITY_DURATION_TICKS`: the countdown an explosion starts.
pub const INSTABILITY_TICKS: i32 = 60;

/// Not unstable (the saved default).
pub const STABLE: i32 = -1;

/// The countdown reached zero and the detonation is due on the next tick post.
/// Saved, so an unloaded chunk resumes the detonation instead of losing it.
pub const ARMED: i32 = -2;

/// A spawner hit by an explosion starts the countdown unless one already runs
/// (`ApothSpawnerTile.beginInstability`'s `isUnstable` guard): counting ticks keep
/// their value, an armed one stays armed, a stable one gets the full duration.
pub fn began_instability(current: i32) -> i32 {
    if current == STABLE {
        INSTABILITY_TICKS
    } else {
        current
    }
}

/// One server tick of the instability state machine: the next saved value and
/// whether the detonation is due now. Upstream's `unstableTicks-- == 0`:
/// sixty decrements, then the detonation on the following tick.
pub fn unstable_tick(ticks: i32) -> (i32, bool) {
    match ticks {
        ARMED => (ARMED, true),
        0 => (ARMED, false),
        n if n > 0 => (n - 1, false),
        _ => (STABLE, false),
    }
}

// ---------------------------------------------------------------------------
// Capturing: an enchanted kill may drop the slain mob's spawn egg
// ---------------------------------------------------------------------------

/// The per-level value of upstream's `apothic_spawners:capturing` enchantment
/// effect (`ASObjects.CAPTURING`, a persisted Float component; 0.005 at
/// 2.0.1, read from the enchantment definition the mod ships).
pub const CAPTURING_CHANCE_PER_LEVEL: f32 = 0.005;

/// Whether a kill with `level` levels of capturing captures the egg, given
/// the level's `nextFloat()` draw in `[0, 1)`: `ASEvents.handleCapturing`
/// captures when `nextFloat() < value * level`.
pub fn captures(roll: f32, level: u32) -> bool {
    roll < CAPTURING_CHANCE_PER_LEVEL * level as f32
}

/// The spawn egg a captured mob drops, named after the entity path
/// (`SpawnEggItem.byId`: `minecraft:zombie` -> `minecraft:zombie_spawn_egg`).
/// The item registry decides whether that egg exists.
pub fn spawn_egg_for(kind: &str) -> String {
    let (namespace, path) = kind.split_once(':').unwrap_or(("minecraft", kind));
    format!("{namespace}:{path}_spawn_egg")
}

// ---------------------------------------------------------------------------
// The banned spawn egg: one blacklist rule for its use and its tooltip
// ---------------------------------------------------------------------------

/// Whether a spawn egg names a mob the blacklist holds (`ASEvents`): using it
/// on a spawner is refused (`handleUseItem`) and its tooltip says so
/// (`handleTooltips`), both asking `type.is(BLACKLISTED_FROM_SPAWNERS)`.
/// `kind` is the egg's mob (`SpawnEggItem.getType`), `blacklisted` the tag's
/// answer. An egg that names no mob is neither refused nor labelled.
pub fn banned(kind: Option<&str>, blacklisted: impl FnOnce(&str) -> bool) -> bool {
    match kind {
        Some(kind) => blacklisted(kind),
        None => false,
    }
}

// ---------------------------------------------------------------------------
// The client display: the contained mob spinning inside the spawner
// ---------------------------------------------------------------------------

/// The item the cage draws for a contained mob: its spawn egg
/// (`SpawnEggItem.byId`). The egg's model, texture and colours are the game's
/// own assets, resolved at runtime from the installed game files, so this
/// package carries no entity model, layer or texture table. `None` for an
/// empty mob id.
pub fn display_egg(mob: &str) -> Option<String> {
    if mob.is_empty() {
        return None;
    }
    Some(spawn_egg_for(mob))
}

/// The display's turn per tick: `SpawnerBlockEntity.clientTick` adds
/// `1000 / (delay + 200)` degrees to the spin each tick and the renderer draws
/// ten times that (the pin's `display_pose`). A saved delay is clamped to the
/// spawner stat's own bounds.
pub fn spin_degrees_per_tick(delay: i32) -> f32 {
    let delay = delay.clamp(0, MAX_DELAY_CEIL) as f32;
    10_000.0 / (delay + 200.0)
}

/// The delay the display's spin follows: the block entity's saved countdown
/// (`BaseSpawner.spawnDelay`, what `clientTick` turns by), or the average of
/// the configured bounds when no countdown is saved.
pub fn spin_delay(saved: Option<i32>, min: i32, max: i32) -> i32 {
    saved.unwrap_or((min + max) / 2)
}

/// The spin phase that keeps the drawn turn on whole animation ticks: `spin`
/// draws `animation_time * degrees_per_tick + phase`, so cancelling the
/// clock's fraction leaves `floor(animation_time) * degrees_per_tick`. Two
/// frames a whole number of turn-ticks apart are then turned exactly alike.
pub fn spin_phase(animation_time: f64, degrees_per_tick: f32) -> f32 {
    let fraction = animation_time - animation_time.floor();
    -(fraction as f32) * degrees_per_tick
}

// ---------------------------------------------------------------------------
// The item's stat tooltip: the spawner's own stats under Shift
// ---------------------------------------------------------------------------

/// The lang key of the hint a spawner item shows without Shift
/// (`ApothSpawnerItem.appendHoverText`).
pub const SHIFT_STATS: &str = "misc.apothic_spawners.shift_stats";

/// The lang key joining a stat's name and its value, `%s: %s`
/// (`SpawnerStat.createTooltip`).
pub const VALUE_CONCAT: &str = "misc.apothic_spawners.value_concat";

/// One line of a spawner item's stat tooltip: the stat's name key and, for a
/// value stat, its formatted value. A flag stat shows only its name when on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatLine {
    pub key: &'static str,
    pub value: Option<String>,
}

/// The stat lines a Shift tooltip lists, in the order upstream's stat registry
/// iterates: the six vanilla numbers always, then each custom stat only when
/// it differs from its default (the health percentage, the flags that are on,
/// the echoing level).
pub fn stat_lines(stats: &Stats) -> Vec<StatLine> {
    let mut lines = vec![
        StatLine {
            key: "stat.apothic_spawners.min_delay",
            value: Some(stats.min_delay.to_string()),
        },
        StatLine {
            key: "stat.apothic_spawners.max_delay",
            value: Some(stats.max_delay.to_string()),
        },
        StatLine {
            key: "stat.apothic_spawners.spawn_count",
            value: Some(stats.spawn_count.to_string()),
        },
        StatLine {
            key: "stat.apothic_spawners.max_nearby_entities",
            value: Some(stats.max_nearby.to_string()),
        },
        StatLine {
            key: "stat.apothic_spawners.req_player_range",
            value: Some(stats.player_range.to_string()),
        },
        StatLine {
            key: "stat.apothic_spawners.spawn_range",
            value: Some(stats.spawn_range.to_string()),
        },
    ];
    if stats.initial_health != 1.0 {
        lines.push(StatLine {
            key: "stat.apothic_spawners.initial_health",
            value: Some(percent(stats.initial_health)),
        });
    }
    for (on, key) in [
        (stats.ignore_players, "stat.apothic_spawners.ignore_players"),
        (
            stats.ignore_conditions,
            "stat.apothic_spawners.ignore_conditions",
        ),
        (
            stats.redstone_control,
            "stat.apothic_spawners.redstone_control",
        ),
        (stats.ignore_light, "stat.apothic_spawners.ignore_light"),
        (stats.no_ai, "stat.apothic_spawners.no_ai"),
        (stats.silent, "stat.apothic_spawners.silent"),
        (stats.youthful, "stat.apothic_spawners.youthful"),
        (stats.burning, "stat.apothic_spawners.burning"),
    ] {
        if on {
            lines.push(StatLine { key, value: None });
        }
    }
    if stats.echoing != 0 {
        lines.push(StatLine {
            key: "stat.apothic_spawners.echoing",
            value: Some(level(stats.echoing)),
        });
    }
    lines
}

/// A stat's value as a percentage with at most two decimals, as upstream's
/// `ATTRIBUTE_MODIFIER_FORMAT` prints `value * 100`: 0.95 is `95%`.
fn percent(value: f32) -> String {
    let mut text = format!("{:.2}", value * 100.0);
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    format!("{text}%")
}

/// An enchanting level as `enchantment.level.N` reads it (upstream formats the
/// echoing stat through that key): I, II, III for the clamped range, the
/// number for a hand-edited value beyond it, a minus sign in front of a
/// negative one.
fn level(value: i32) -> String {
    match value {
        1 => "I".to_owned(),
        2 => "II".to_owned(),
        3 => "III".to_owned(),
        other if other < 0 => format!("-{}", level(-other)),
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------------------
// The modifier items' own tooltips
// ---------------------------------------------------------------------------

/// One line a modifier item's own tooltip adds, carrying what upstream's JEI
/// category (`SpawnerCategory`) draws for that modifier: the stat message it
/// prints beside the recipe, the stat's description on hover, the declared
/// min/max bounds and the spawner/offhand hints. The item is a vanilla one
/// (sugar, a clock, wool...), so this is the global `item_tooltip` hook, not
/// an ItemPart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModifierLine {
    /// `concat` (`%s %s`): an ADD-mode change, the formatted value then the
    /// stat's name, e.g. `-10 Min Spawn Delay`.
    Concat { stat: &'static str, value: String },
    /// `on`/`off` (`%s: On` / `%s: Off`): a boolean SET-mode change.
    Flag { stat: &'static str, on: bool },
    /// `stat.<id>.desc`: the stat's description.
    Description { stat: &'static str },
    /// `min_value`: the least the stat may reach.
    Min(String),
    /// `max_value`: the most the stat may reach.
    Max(String),
    /// `offhand`: the inverse recipe's catalyst sits in the off hand.
    OffHand,
    /// `not_consumed`: the offhand catalyst is kept.
    NotConsumed,
    /// `rclick_spawner`: what the item is used on.
    RightClickSpawner,
}

/// The lines a modifier item's own tooltip adds: its stat message and
/// description, the bounds its recipe declares, and the hints. With quartz in
/// the offhand the inverse recipe is described instead. Empty for an item that
/// is not a modifier.
pub fn modifier_lines(item: &str, offhand: Option<&str>) -> Vec<ModifierLine> {
    let Some(row) = modifier_row(item) else {
        return Vec::new();
    };
    let inverse = is_inverse(offhand);
    let change = if inverse { row.inverse } else { row.forward };
    let (min, max) = if inverse {
        row.inverse_bounds
    } else {
        row.forward_bounds
    };
    let mut lines = Vec::with_capacity(6);
    lines.push(match flag_value(change) {
        Some(on) => ModifierLine::Flag { stat: row.stat, on },
        None => {
            let number = change.number().unwrap_or_default();
            let mut value = change.format(number);
            // getStatMessage puts a "+" in front of a positive integer value.
            if number as i32 > 0 {
                value.insert(0, '+');
            }
            ModifierLine::Concat {
                stat: row.stat,
                value,
            }
        }
    });
    lines.push(ModifierLine::Description { stat: row.stat });
    if let Some(min) = min {
        lines.push(ModifierLine::Min(change.format(min)));
    }
    if let Some(max) = max {
        lines.push(ModifierLine::Max(change.format(max)));
    }
    if inverse {
        // The offhand slot of the inverse recipe: quartz is held there and
        // the recipe does not consume it (`consumes_offhand` is false).
        lines.push(ModifierLine::OffHand);
        lines.push(ModifierLine::NotConsumed);
    }
    lines.push(ModifierLine::RightClickSpawner);
    lines
}

impl Change {
    /// The numeric delta, or `None` for a boolean flag.
    fn number(self) -> Option<f64> {
        match self {
            Change::MinDelay(v)
            | Change::MaxDelay(v)
            | Change::SpawnCount(v)
            | Change::MaxNearby(v)
            | Change::PlayerRange(v)
            | Change::SpawnRange(v)
            | Change::Echoing(v) => Some(f64::from(v)),
            Change::InitialHealth(v) => Some(f64::from(v)),
            _ => None,
        }
    }

    /// The stat's own formatting of a number (`SpawnerStat.formatValue`): a
    /// vanilla number as it is, the initial health as a percentage, the echoing
    /// level as its numeral.
    fn format(self, number: f64) -> String {
        match self {
            Change::InitialHealth(_) => percent(number as f32),
            Change::Echoing(_) => level(number as i32),
            _ => number.to_string(),
        }
    }
}

/// The boolean a flag change sets, or `None` for a numeric change.
fn flag_value(change: Change) -> Option<bool> {
    match change {
        Change::IgnorePlayers(on)
        | Change::IgnoreConditions(on)
        | Change::RedstoneControl(on)
        | Change::IgnoreLight(on)
        | Change::NoAi(on)
        | Change::Silent(on)
        | Change::Youthful(on)
        | Change::Burning(on) => Some(on),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_draws_the_contained_mobs_spawn_egg() {
        // The cage draws the mob's spawn egg; the egg's model and texture are
        // the game's own, resolved at runtime (no table in this package).
        assert_eq!(
            display_egg("minecraft:zombie"),
            Some("minecraft:zombie_spawn_egg".to_string())
        );
        // A modded id keeps its namespace and path.
        assert_eq!(
            display_egg("mymod:golem"),
            Some("mymod:golem_spawn_egg".to_string())
        );
        // No mob id: nothing to draw.
        assert_eq!(display_egg(""), None);
    }

    #[test]
    fn the_display_turns_faster_as_the_spawn_delay_falls() {
        // spin += 1000/(delay+200) degrees a tick, drawn ten times over.
        assert_eq!(spin_degrees_per_tick(200), 25.0);
        assert_eq!(spin_degrees_per_tick(800), 10.0);
        assert_eq!(spin_degrees_per_tick(0), 50.0);
        // A saved delay outside the spawner stat's range is clamped.
        assert_eq!(spin_degrees_per_tick(-40), 50.0);
        assert_eq!(spin_degrees_per_tick(5000), 10_000.0 / 1800.0);
    }

    #[test]
    fn the_spin_follows_the_saved_countdown_not_the_average_delay() {
        // BaseSpawner.clientTick turns the display by 1000/(spawnDelay+200)
        // degrees a tick, and `spawnDelay` is the saved countdown: a spawner
        // nearly due turns far faster than one just reset.
        assert_eq!(spin_delay(Some(50), 200, 800), 50);
        assert_eq!(spin_delay(Some(800), 200, 800), 800);
        let fast = spin_degrees_per_tick(spin_delay(Some(50), 200, 800));
        let slow = spin_degrees_per_tick(spin_delay(Some(800), 200, 800));
        assert_eq!(fast, 40.0);
        assert_eq!(slow, 10.0);
        assert!(fast > 2.0 * slow, "fast {fast} is not twice slow {slow}");
        // With no saved countdown the average of the bounds is drawn, the same
        // turn for both: the defect this replaces.
        assert_eq!(spin_delay(None, 200, 800), 500);
        assert_eq!(spin_degrees_per_tick(500), 10_000.0 / 700.0);
    }

    #[test]
    fn a_blacklisted_egg_gets_the_banned_line() {
        // ASEvents.handleTooltips tests the same condition as handleUseItem:
        // the egg's mob is in apothic_spawners:blacklisted_from_spawners.
        let blacklist = |kind: &str| kind == "minecraft:elder_guardian";
        assert!(banned(Some("minecraft:elder_guardian"), blacklist));
        assert!(!banned(Some("minecraft:zombie"), blacklist));
        // A stack that names no mob has nothing to look up.
        assert!(!banned(None, |_| true));
    }

    #[test]
    fn defaults_are_vanilla_spawners() {
        let stats = Stats::default();
        assert_eq!(stats.min_delay, 200);
        assert_eq!(stats.max_delay, 800);
        assert_eq!(stats.spawn_count, 4);
        assert_eq!(stats.max_nearby, 6);
        assert_eq!(stats.player_range, 16);
        assert_eq!(stats.spawn_range, 4);
        assert_eq!(stats.initial_health, 1.0);
        assert_eq!(stats.echoing, 0);
        assert!(!stats.no_ai);
    }

    #[test]
    fn every_modifier_changes_exactly_one_stat_by_its_upstream_delta() {
        // `ASRecipeProvider`'s whole table: one item per stat, applied to the
        // defaults. Each row names the only field that may differ.
        let cases: [(&str, Stats); 16] = [
            (
                "minecraft:sugar",
                Stats {
                    min_delay: 190,
                    ..Default::default()
                },
            ),
            (
                "minecraft:clock",
                Stats {
                    max_delay: 780,
                    ..Default::default()
                },
            ),
            (
                "minecraft:fermented_spider_eye",
                Stats {
                    spawn_count: 6,
                    ..Default::default()
                },
            ),
            (
                "minecraft:ghast_tear",
                Stats {
                    max_nearby: 8,
                    ..Default::default()
                },
            ),
            (
                "minecraft:prismarine_crystals",
                Stats {
                    player_range: 20,
                    ..Default::default()
                },
            ),
            (
                "minecraft:piston",
                Stats {
                    spawn_range: 6,
                    ..Default::default()
                },
            ),
            (
                "minecraft:pointed_dripstone",
                Stats {
                    initial_health: 0.95,
                    ..Default::default()
                },
            ),
            (
                "minecraft:echo_shard",
                Stats {
                    echoing: 1,
                    ..Default::default()
                },
            ),
            (
                "minecraft:nether_star",
                Stats {
                    ignore_players: true,
                    ..Default::default()
                },
            ),
            (
                "minecraft:conduit",
                Stats {
                    ignore_conditions: true,
                    ..Default::default()
                },
            ),
            (
                "minecraft:comparator",
                Stats {
                    redstone_control: true,
                    ..Default::default()
                },
            ),
            (
                "minecraft:soul_lantern",
                Stats {
                    ignore_light: true,
                    ..Default::default()
                },
            ),
            (
                "minecraft:chorus_fruit",
                Stats {
                    no_ai: true,
                    ..Default::default()
                },
            ),
            (
                "minecraft:golden_dandelion",
                Stats {
                    youthful: true,
                    ..Default::default()
                },
            ),
            (
                "minecraft:campfire",
                Stats {
                    burning: true,
                    ..Default::default()
                },
            ),
            (
                "minecraft:white_wool",
                Stats {
                    silent: true,
                    ..Default::default()
                },
            ),
        ];
        for (item, expected) in cases {
            let forward =
                change_for(item, None).unwrap_or_else(|| panic!("{item} is not a modifier"));
            let mut stats = Stats::default();
            assert!(apply(&mut stats, forward), "{item} changed nothing");
            assert_eq!(stats, expected, "{item} did not apply its upstream delta");
            // Quartz in the offhand applies the inverse and returns the stat
            // to its default (no bound is reached from a default).
            let inverse = change_for(item, Some("minecraft:quartz"))
                .unwrap_or_else(|| panic!("{item} has no inverse"));
            assert!(
                apply(&mut stats, inverse),
                "{item}'s inverse changed nothing"
            );
            assert_eq!(
                stats,
                Stats::default(),
                "{item}'s inverse did not restore the default"
            );
        }
    }

    #[test]
    fn a_boolean_modifier_that_already_holds_its_value_is_a_no_op() {
        let mut stats = Stats::default();
        assert!(apply(&mut stats, Change::NoAi(true)));
        assert!(!apply(&mut stats, Change::NoAi(true)));
        assert!(stats.no_ai);
        assert!(apply(&mut stats, Change::NoAi(false)));
        assert!(!stats.no_ai);
    }

    #[test]
    fn quartz_turns_a_modifier_into_its_inverse() {
        assert_eq!(
            change_for("minecraft:sugar", Some("minecraft:quartz")),
            Some(Change::MinDelay(10))
        );
        assert_eq!(
            change_for("minecraft:campfire", Some("minecraft:quartz")),
            Some(Change::Burning(false))
        );
        assert_eq!(
            change_for("minecraft:stick", Some("minecraft:quartz")),
            None
        );
    }

    #[test]
    fn modifiers_clamp_at_upstreams_bounds() {
        let mut stats = Stats {
            min_delay: 25,
            spawn_count: 3,
            initial_health: 0.22,
            echoing: 3,
            ..Default::default()
        };
        assert!(apply(&mut stats, Change::MinDelay(-10)));
        assert_eq!(stats.min_delay, 20);
        assert!(!apply(&mut stats, Change::MinDelay(-10)));
        assert!(apply(&mut stats, Change::SpawnCount(-2)));
        assert_eq!(stats.spawn_count, 1);
        assert!(apply(&mut stats, Change::InitialHealth(-0.05)));
        assert!((stats.initial_health - 0.2).abs() < 1e-6);
        assert!(!apply(&mut stats, Change::Echoing(1)));
        assert_eq!(stats.echoing, 3);
    }

    #[test]
    fn wool_is_the_silent_modifier() {
        assert_eq!(
            change_for("minecraft:white_wool", None),
            Some(Change::Silent(true))
        );
        assert_eq!(
            change_for("minecraft:red_wool", Some("minecraft:quartz")),
            Some(Change::Silent(false))
        );
        assert_eq!(change_for("minecraft:wool", None), None);
    }

    #[test]
    fn delay_draws_stay_inside_the_bounds() {
        assert_eq!(spawn_delay(200, 800, 0), 200);
        assert_eq!(spawn_delay(200, 800, 599), 799);
        assert_eq!(spawn_delay(200, 800, 600), 200);
        assert_eq!(spawn_delay(40, 40, 17), 40);
        assert_eq!(next_delay(1, 20, 40, 0), (0, false));
        assert_eq!(next_delay(0, 20, 40, 0), (20, true));
        assert_eq!(next_delay(-1, 20, 40, 0), (20, false));
    }

    #[test]
    fn activation_needs_players_and_power_only_when_asked() {
        assert!(activated(false, true, false, false));
        assert!(!activated(false, false, false, true));
        assert!(activated(true, false, false, false));
        assert!(!activated(true, true, true, false));
        assert!(activated(true, false, true, true));
    }

    #[test]
    fn spawn_area_is_a_flat_box_around_the_spawner() {
        let center = [10, 64, -4];
        assert!(in_spawn_area(center, [10, 64, -4], 4));
        assert!(in_spawn_area(center, [14, 65, 0], 4));
        assert!(!in_spawn_area(center, [15, 64, -4], 4));
        assert!(!in_spawn_area(center, [10, 66, -4], 4));
    }

    #[test]
    fn health_is_a_clamped_fraction_of_max() {
        assert_eq!(health_for(20.0, 1.0), 20.0);
        assert_eq!(health_for(20.0, 0.5), 10.0);
        assert_eq!(health_for(20.0, 0.0), 4.0);
        assert_eq!(health_for(20.0, 5.0), 20.0);
    }

    #[test]
    fn a_blown_up_spawner_counts_sixty_ticks_then_detonates_once() {
        // A stable spawner starts the countdown; a running one keeps it, and an
        // armed one is not restarted by a second explosion.
        assert_eq!(began_instability(STABLE), INSTABILITY_TICKS);
        assert_eq!(began_instability(30), 30);
        assert_eq!(began_instability(ARMED), ARMED);

        // Exactly sixty counting ticks from the start to the armed state...
        let mut ticks = began_instability(STABLE);
        let mut counting = 0;
        while ticks != ARMED {
            let (next, detonate) = unstable_tick(ticks);
            assert!(!detonate, "the detonation must wait for the armed tick");
            ticks = next;
            counting += 1;
        }
        assert_eq!(counting, 61, "60 decrements (60 -> 0) then 0 -> armed");

        // ... and the armed tick detonates once, then stays quiet.
        assert_eq!(unstable_tick(ARMED), (ARMED, true));
        assert_eq!(unstable_tick(STABLE), (STABLE, false));
    }

    #[test]
    fn the_spin_phase_keeps_the_turn_on_whole_ticks() {
        // `spin` draws `animation_time * degrees_per_tick + phase`: the
        // frame's fraction cancels, so the drawn angle is the whole tick's.
        for (time, speed) in [(12.25_f64, 10.0_f32), (48.25, 10.0), (7.5, 5.714)] {
            let drawn = time as f32 * speed + spin_phase(time, speed);
            let whole = time.floor() as f32 * speed;
            assert!(
                (drawn - whole).abs() < 1e-3,
                "{time}: {drawn} is not {whole}"
            );
        }
        // A whole spin period later (36 ticks at 10 degrees) is one more turn.
        let first = 12.25_f32 * 10.0 + spin_phase(12.25, 10.0);
        let later = 48.25_f32 * 10.0 + spin_phase(48.25, 10.0);
        assert!(
            ((later - first) - 360.0).abs() < 1e-3,
            "{first} then {later}"
        );
    }

    #[test]
    fn capturing_drops_the_egg_at_upstreams_chance_per_level() {
        // ASEvents.handleCapturing: nextFloat() < value * level, value 0.005.
        assert!((CAPTURING_CHANCE_PER_LEVEL - 0.005).abs() < f32::EPSILON);
        // Level 1 is a 0.5% chance: 0.004 captures, 0.005 does not (strict <).
        assert!(captures(0.004, 1));
        assert!(!captures(0.005, 1));
        // Level 3 is 1.5%.
        assert!(captures(0.014, 3));
        assert!(!captures(0.015, 3));
        // 200 levels reach a certainty (nextFloat stays below 1); 199 do not.
        assert!(captures(0.999_999, 200));
        assert!(!captures(0.999_999, 199));
        // No enchantment, no capture.
        assert!(!captures(0.0, 0));
    }

    #[test]
    fn a_captured_egg_is_named_after_the_mob() {
        assert_eq!(
            spawn_egg_for("minecraft:zombie"),
            "minecraft:zombie_spawn_egg"
        );
        assert_eq!(spawn_egg_for("minecraft:pig"), "minecraft:pig_spawn_egg");
        assert_eq!(spawn_egg_for("example:thing"), "example:thing_spawn_egg");
    }

    #[test]
    fn a_spawner_tooltip_lists_its_stats_under_shift() {
        // The six vanilla numbers always show, in the stat registry's order.
        let lines = stat_lines(&Stats::default());
        assert_eq!(lines.len(), 6);
        assert_eq!(lines[0].key, "stat.apothic_spawners.min_delay");
        assert_eq!(lines[1].key, "stat.apothic_spawners.max_delay");
        assert_eq!(lines[2].key, "stat.apothic_spawners.spawn_count");
        assert_eq!(lines[3].key, "stat.apothic_spawners.max_nearby_entities");
        assert_eq!(lines[4].key, "stat.apothic_spawners.req_player_range");
        assert_eq!(lines[5].key, "stat.apothic_spawners.spawn_range");
        assert_eq!(lines[0].value.as_deref(), Some("200"));
        assert_eq!(lines[5].value.as_deref(), Some("4"));
        // A custom stat shows only when it differs from its default.
        let changed = Stats {
            initial_health: 0.95,
            no_ai: true,
            echoing: 2,
            ..Default::default()
        };
        let lines = stat_lines(&changed);
        assert_eq!(lines.len(), 9);
        assert_eq!(lines[6].value.as_deref(), Some("95%"));
        assert_eq!(lines[7].key, "stat.apothic_spawners.no_ai");
        assert_eq!(lines[7].value, None);
        assert_eq!(lines[8].value.as_deref(), Some("II"));
        // Two decimals at most, trailing zeros trimmed.
        assert_eq!(percent(0.9), "90%");
        assert_eq!(percent(0.125), "12.5%");
        // The clamped echoing range prints numerals; beyond it, the number.
        assert_eq!(level(1), "I");
        assert_eq!(level(3), "III");
        assert_eq!(level(5), "5");
    }

    #[test]
    fn a_modifier_item_lists_its_change_its_bounds_and_the_hint() {
        // SpawnerCategory draws each modifier's stat message beside its recipe
        // and, on hover, the stat's description and its declared bounds;
        // adapted to the item's own tooltip, which also says what it is for.
        assert_eq!(
            modifier_lines("minecraft:sugar", None),
            vec![
                ModifierLine::Concat {
                    stat: "stat.apothic_spawners.min_delay",
                    value: "-10".to_owned(),
                },
                ModifierLine::Description {
                    stat: "stat.apothic_spawners.min_delay",
                },
                ModifierLine::Min("20".to_owned()),
                ModifierLine::RightClickSpawner,
            ]
        );
        // A boolean modifier sets its flag: upstream's on/off line, no bounds.
        assert_eq!(
            modifier_lines("minecraft:chorus_fruit", None),
            vec![
                ModifierLine::Flag {
                    stat: "stat.apothic_spawners.no_ai",
                    on: true,
                },
                ModifierLine::Description {
                    stat: "stat.apothic_spawners.no_ai",
                },
                ModifierLine::RightClickSpawner,
            ]
        );
        // Quartz in the offhand selects the inverse recipe: its own delta and
        // bounds, and the offhand catalyst is kept.
        assert_eq!(
            modifier_lines("minecraft:sugar", Some("minecraft:quartz")),
            vec![
                ModifierLine::Concat {
                    stat: "stat.apothic_spawners.min_delay",
                    value: "+10".to_owned(),
                },
                ModifierLine::Description {
                    stat: "stat.apothic_spawners.min_delay",
                },
                ModifierLine::Max("1600".to_owned()),
                ModifierLine::OffHand,
                ModifierLine::NotConsumed,
                ModifierLine::RightClickSpawner,
            ]
        );
        // Every modifier item of the table has lines; a non-modifier none.
        for item in [
            "minecraft:clock",
            "minecraft:fermented_spider_eye",
            "minecraft:ghast_tear",
            "minecraft:prismarine_crystals",
            "minecraft:piston",
            "minecraft:pointed_dripstone",
            "minecraft:echo_shard",
            "minecraft:nether_star",
            "minecraft:conduit",
            "minecraft:comparator",
            "minecraft:soul_lantern",
            "minecraft:chorus_fruit",
            "minecraft:golden_dandelion",
            "minecraft:campfire",
            "minecraft:white_wool",
        ] {
            assert!(
                !modifier_lines(item, None).is_empty(),
                "{item} has no tooltip"
            );
        }
        assert_eq!(modifier_lines("minecraft:stick", None), Vec::new());
        // A percentage and a level numeral use the stat's own format.
        let health = modifier_lines("minecraft:pointed_dripstone", None);
        assert_eq!(
            health[0],
            ModifierLine::Concat {
                stat: "stat.apothic_spawners.initial_health",
                value: "-5%".to_owned(),
            }
        );
        assert_eq!(health[2], ModifierLine::Min("20%".to_owned()));
        let echoing = modifier_lines("minecraft:echo_shard", Some("minecraft:quartz"));
        assert_eq!(
            echoing[0],
            ModifierLine::Concat {
                stat: "stat.apothic_spawners.echoing",
                value: "-I".to_owned(),
            }
        );
        assert_eq!(echoing[2], ModifierLine::Min("0".to_owned()));
    }

    #[test]
    fn the_config_file_sets_every_spawner_option() {
        // ASConfig reads config/apotheosis/apothic_spawners.cfg: a Placebo
        // Configuration, a [general] section of Key = value lines.
        let text = "\
# Apotheosis Spawner Module Configuration

[general]
    Spawner Silk Level = 0
    Spawner Silk Damage = 250
    Spawners Drop Empty = true
    Entity Despawn Delay = 1200
";
        assert_eq!(
            parse_config(text),
            ASConfig {
                spawner_silk_level: 0,
                spawner_silk_damage: 250,
                spawners_drop_empty: true,
                entity_despawn_delay: 1200,
            }
        );
        // An absent file reads upstream's defaults.
        assert_eq!(parse_config(""), ASConfig::default());
        assert_eq!(
            ASConfig::default(),
            ASConfig {
                spawner_silk_level: 1,
                spawner_silk_damage: 100,
                spawners_drop_empty: false,
                entity_despawn_delay: 600,
            }
        );
        // The default text the game writes parses back to the defaults.
        assert_eq!(parse_config(DEFAULT_CONFIG_TEXT), ASConfig::default());
    }

    #[test]
    fn the_config_file_clamps_and_ignores_what_it_cannot_read() {
        // getInt clamps to each key's declared range: silk level -1..127,
        // damage 0..100000, despawn 0..24000.
        let text = "\
[general]
Spawner Silk Level = 999
Spawner Silk Damage = -5
Entity Despawn Delay = 99999
";
        let config = parse_config(text);
        assert_eq!(config.spawner_silk_level, 127);
        assert_eq!(config.spawner_silk_damage, 0);
        assert_eq!(config.entity_despawn_delay, 24000);
        // A value that is not a number keeps the default; a key outside
        // [general] belongs to another config entry and is not read.
        let text = "[general]\nSpawner Silk Level = lots\n[other]\nSpawner Silk Damage = 7\n";
        let config = parse_config(text);
        assert_eq!(config.spawner_silk_level, 1);
        assert_eq!(config.spawner_silk_damage, 100);
        // -1 is a value, not a missing key.
        assert_eq!(
            parse_config("[general]\nSpawner Silk Level = -1\n").spawner_silk_level,
            -1
        );
    }

    #[test]
    fn the_silk_level_decides_whether_a_break_harvests() {
        // ApothSpawnerBlock.getDrops: -1 disables the drop, 0 always drops,
        // n drops at silk touch >= n.
        assert!(harvests_spawner(0, 0));
        assert!(!harvests_spawner(1, 0));
        assert!(harvests_spawner(1, 1));
        assert!(harvests_spawner(1, 3));
        assert!(!harvests_spawner(2, 1));
        assert!(harvests_spawner(2, 2));
        assert!(!harvests_spawner(-1, 0));
        assert!(!harvests_spawner(-1, 127));
    }

    #[test]
    fn a_silk_harvest_costs_the_configured_durability() {
        // playerDestroy: hurtAndBreak(spawnerSilkDamage - 1) after vanilla's
        // own point, only when the configured damage is above 1.
        assert_eq!(extra_silk_damage(100), 99);
        assert_eq!(extra_silk_damage(2), 1);
        assert_eq!(extra_silk_damage(1), 0);
        assert_eq!(extra_silk_damage(0), 0);
        // The bridge replaces vanilla's break, so it applies the whole damage.
        assert_eq!(silk_damage(100), 100);
        assert_eq!(silk_damage(1), 1);
        assert_eq!(silk_damage(0), 1);
    }

    #[test]
    fn a_spawned_mob_is_kept_from_despawning_until_its_delay_ends() {
        // ASEvents.onDespawn denies the despawn while the delay has not
        // elapsed for a spawner-spawned mob.
        assert!(despawn_denied(600, 0, true));
        assert!(despawn_denied(600, 600, true));
        assert!(!despawn_denied(600, 601, true));
        assert!(!despawn_denied(600, 12, false));
        assert!(!despawn_denied(0, 1, true));
    }

    #[test]
    fn the_echoing_tag_carries_the_spawners_level_to_the_death_hooks() {
        // The spawner stamps its echoing level on the mob it made; the death
        // hooks read it back (upstream: persistent data `apothic_spawners:echoing`).
        assert_eq!(echoing_tag(3), "apothic_spawners.echoing.3");
        let spawned = "apothic_spawners.spawner_spawned apothic_spawners.echoing.3";
        assert_eq!(echoing_level(spawned.split_whitespace()), 3);
        assert_eq!(echoing_level(std::iter::empty::<&str>()), 0);
        // A second stamp at a higher level: the highest wins.
        let twice = "apothic_spawners.echoing.1 apothic_spawners.echoing.2";
        assert_eq!(echoing_level(twice.split_whitespace()), 2);
        // A malformed, zero or unrelated tag is no level.
        let bad = "apothic_spawners.echoing.x minecraft.foo";
        assert_eq!(echoing_level(bad.split_whitespace()), 0);
        let zero = "apothic_spawners.echoing.0";
        assert_eq!(echoing_level(zero.split_whitespace()), 0);
    }

    #[test]
    fn echoing_rerolls_the_loot_once_a_level_and_multiplies_the_experience() {
        // ASEvents.handleEchoing: one more roll of the mob's loot table a level.
        assert_eq!(echoing_rolls(3), 3);
        assert_eq!(echoing_rolls(0), 0);
        // ASEvents.handleEchoingXp: dropped experience * (1 + levels).
        assert_eq!(echoed_experience(2, 3), 8);
        assert_eq!(echoed_experience(3, 0), 3);
        assert_eq!(echoed_experience(0, 3), 0);
    }

    #[test]
    fn a_movable_no_ai_mob_is_recognised_by_its_tag() {
        // ASEvents reads `apotheosis:movable` from the mob's persistent data.
        assert!(movable(["apotheosis.movable"]));
        assert!(movable([
            "apothic_spawners.spawner_spawned",
            "apotheosis.movable"
        ]));
        // Exact: another tag, a prefix or an empty list is not the flag.
        assert!(!movable(["apotheosis.movable.x"]));
        assert!(!movable(["minecraft.foo"]));
        assert!(!movable(std::iter::empty::<&str>()));
    }

    #[test]
    fn only_a_no_ai_movable_mob_refuses_a_teleport() {
        // The refusal is scoped to the no-AI mobs the flag was made for: a
        // tagged AI mob, or a non-mob (no no-AI state), moves normally.
        assert!(refuses_teleport(true, true));
        assert!(!refuses_teleport(false, true));
        assert!(!refuses_teleport(true, false));
        assert!(!refuses_teleport(false, false));
    }

    #[test]
    fn only_a_no_ai_movable_parent_passes_the_flag_to_its_children() {
        // ASEvents.split: `if (parent.isNoAi()) { if (movable) children... }`.
        assert!(split_propagates(true, true));
        assert!(!split_propagates(true, false));
        assert!(!split_propagates(false, true));
        assert!(!split_propagates(false, false));
    }

    #[test]
    fn a_split_child_joins_its_parents_record() {
        // The parent split into two children at 10.5 64 10.5.
        let mut pending = vec![PendingSplit {
            dimension: "minecraft:overworld".to_owned(),
            kind: "minecraft:slime".to_owned(),
            position: [10.5, 64.0, 10.5],
            remaining: 2,
        }];
        // A join of another kind or dimension, or far away, is nobody's child.
        assert!(!claims_split_child(
            &mut pending,
            "minecraft:overworld",
            "minecraft:magma_cube",
            [10.5, 64.5, 10.5],
        ));
        assert!(!claims_split_child(
            &mut pending,
            "minecraft:the_nether",
            "minecraft:slime",
            [10.5, 64.5, 10.5],
        ));
        assert!(!claims_split_child(
            &mut pending,
            "minecraft:overworld",
            "minecraft:slime",
            [40.5, 64.5, 10.5],
        ));
        assert_eq!(pending[0].remaining, 2, "a miss consumed a child");
        // The children join beside the parent: one at a time, twice.
        assert!(claims_split_child(
            &mut pending,
            "minecraft:overworld",
            "minecraft:slime",
            [11.2, 64.5, 10.5],
        ));
        assert_eq!(pending[0].remaining, 1);
        assert!(claims_split_child(
            &mut pending,
            "minecraft:overworld",
            "minecraft:slime",
            [9.8, 64.5, 10.5],
        ));
        // The record is gone: a third slime join is not one of the children.
        assert!(pending.is_empty());
        assert!(!claims_split_child(
            &mut pending,
            "minecraft:overworld",
            "minecraft:slime",
            [10.5, 64.5, 10.5],
        ));
    }

    #[test]
    fn the_two_ignore_stats_bypass_the_monsters_darkness_rule() {
        // A zombie on bedrock in daylight (sky 15, block 0) fails vanilla's
        // Monster.isDarkEnoughToSpawn (sky 15 > the 0..31 roll, brightness 15 > 7).
        let dark = dark_enough(15, 0, 0, false, 0, 7, 0);
        assert!(!dark, "daylight must fail the monster light rule");
        assert!(!passes_spawn_conditions(
            "minecraft:zombie",
            false,
            false,
            dark
        ));
        assert!(passes_spawn_conditions(
            "minecraft:zombie",
            true,
            false,
            dark
        ));
        assert!(passes_spawn_conditions(
            "minecraft:zombie",
            false,
            true,
            dark
        ));
        // At midnight (sky 0) the default stats let the same zombie through.
        assert!(dark_enough(0, 0, 0, false, 0, 7, 0));
        assert!(passes_spawn_conditions(
            "minecraft:zombie",
            false,
            false,
            true
        ));
        // A pig has no monster light rule.
        assert!(passes_spawn_conditions(
            "minecraft:pig",
            false,
            false,
            false
        ));
    }

    #[test]
    fn dark_enough_follows_vanillas_sky_block_and_dimension_limits() {
        // The sky roll (next_int_bound(32)) gates the sky light before the
        // dimension's brightness sample.
        assert!(!dark_enough(8, 0, 0, false, 0, 12, 7));
        assert!(dark_enough(8, 0, 0, false, 0, 12, 8));
        // The dimension's block-light limit rejects a torch-lit spot when 0.
        assert!(!dark_enough(0, 1, 0, false, 0, 7, 0));
        assert!(dark_enough(0, 1, 0, false, 15, 7, 0));
        // Thunder (or sky darken) lowers the effective sky brightness.
        assert!(!dark_enough(12, 0, 0, false, 15, 7, 12));
        assert!(dark_enough(12, 0, 0, true, 15, 7, 12));
        assert!(dark_enough(12, 0, 10, false, 15, 7, 12));
    }
}
