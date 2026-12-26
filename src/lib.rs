//! Apothic Spawners for Horizon — one flat SDK package (mod API 0.2).
//!
//! A clean-room Rust rewrite of [Apothic Spawners](https://github.com/Shadows-of-Fire/Apothic-Spawners)
//! 2.0.1 (MIT). Re-cut 2026-12-18 from the retired `.hnmod` + `mixins/` bundle
//! to the SDK-v2 format, re-pinned 2026-12-23 to `c666da0`: the behaviour is this
//! `impl mod_api::Hooks` plus the Parts in [`spawner`], the carried content is
//! `assets/` and `data/`, and the pure rules (stats, modifiers, delay draw,
//! instability) are [`runtime`].
//!
//! Upstream replaces vanilla's spawner block entity and item at runtime.
//! Horizon content mods cannot replace a vanilla block, so this port adds
//! `apothic_spawners:spawner` (the vanilla spawner model and settings) and
//! bridges the vanilla block: its silk-touch drop becomes ours, our item
//! converts it in place, and modifier/egg clicks work on both.
//!
//! Licence: the port code is MIT, as upstream is (Copyright (c) 2024-2025
//! Stormraven Studios, LLC, attributed in LICENSE). Upstream reserves its art
//! (LICENSE_ASSETS), so no upstream art is shipped: textures are the game's
//! own, resolved at runtime. See LICENSE.
use mod_api::{
    self, BlockDropsEvent, ClientHost, EnderEntityTeleportEvent, EntityJoinLevelEvent,
    EntityTickListenedEvent, EntityTickPreEvent, ExplosionDetonateEvent, Flow, Hooks, HostSide,
    ItemTooltipEvent, LevelHost, LevelTickPostEvent, LivingDropsEvent, LoopContext, MobSplitEvent,
    Registrar, RegistrationContext, ServerHost, SpreadPlayersTeleportEvent, TeleportCommandEvent,
};

mod spawner;

pub mod runtime;

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Declare the spawner: its block entity type with its Part, the block Part
    /// on our block and on vanilla's (the bridge), and the item Part.
    fn register(&self, registrar: &mut dyn Registrar, context: &RegistrationContext) {
        spawner::declare(registrar, context);
    }

    /// A block broke: a silk-touch break of our spawner keeps its stats on the
    /// dropped item; without silk touch it drops nothing.
    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        spawner::on_block_drops(level, event)
    }

    /// An explosion: an Apothic Spawner in the blast is spared and becomes
    /// unstable instead of being destroyed.
    fn explosion_detonate(
        &self,
        host: &mut dyn ServerHost,
        event: &mut ExplosionDetonateEvent<'_>,
    ) {
        spawner::on_explosion_detonate(host, event);
    }

    /// End of a level tick: an armed instability detonates here, outside the
    /// ticking block entity's borrow.
    fn level_tick_post(&self, host: HostSide<'_>, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        spawner::on_level_tick_post(host, event.level);
    }

    /// A mob died: a kill whose weapon carries the capturing enchantment may
    /// drop the mob's spawn egg (`ASEvents.handleCapturing`).
    fn living_drops(&self, host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) -> Flow {
        spawner::on_living_drops(host, event)
    }

    /// A mob's loot table rolled: an echoing mob rolls it again once a level
    /// (`ASEvents.handleEchoing`).
    fn loot_drops(&self, host: &mut dyn ServerHost, event: &mut mod_api::LootDropsEvent<'_>) {
        spawner::on_loot_drops(host, event);
    }

    /// A mob's experience is about to drop: an echoing mob's is multiplied by
    /// `1 + levels` (`ASEvents.handleEchoingXp`).
    fn living_experience_drop(
        &self,
        host: &mut dyn ServerHost,
        event: &mut mod_api::LivingExperienceDropEvent<'_>,
    ) -> Flow {
        spawner::on_living_experience_drop(host, event)
    }

    /// An item's finished tooltip: a blacklisted spawn egg says it cannot be
    /// used on a spawner (`ASEvents.handleTooltips`).
    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        spawner::on_item_tooltip(host, event);
    }

    /// The config files this mod keeps (upstream's `apothic_spawners.cfg`).
    fn register_configs(&self, host: HostSide<'_>, event: &mut mod_api::RegisterConfigsEvent<'_>) {
        spawner::on_register_configs(host, event);
    }

    /// Our config was read: the live settings.
    fn config_loading(&self, host: HostSide<'_>, event: &mut mod_api::ConfigLoadingEvent<'_>) {
        spawner::on_config_loading(host, event);
    }

    /// Our config's file changed on disk: re-read it.
    fn config_reloading(&self, host: HostSide<'_>, event: &mut mod_api::ConfigReloadingEvent<'_>) {
        spawner::on_config_reloading(host, event);
    }

    /// A mob is finalized: a spawner-spawned one is tagged for its despawn check.
    fn finalize_spawn(
        &self,
        host: &dyn mod_api::Host,
        event: &mut mod_api::FinalizeSpawnEvent<'_>,
    ) -> Flow {
        spawner::on_finalize_spawn(host, event)
    }

    /// A mob is about to despawn: a spawner-spawned one waits out the delay.
    fn mob_despawn(&self, host: &dyn mod_api::Host, event: &mut mod_api::MobDespawnEvent<'_>) {
        spawner::on_mob_despawn(host, event);
    }

    /// Whether this mod listens to `entity_tick_pre`: an opt-in gate the hook needs.
    fn entity_tick_listened(&self, host: &mut dyn ServerHost, event: &mut EntityTickListenedEvent) {
        spawner::on_entity_tick_listened(host, event);
    }

    /// An entity is about to tick: the movable flag of the mobs the ender
    /// teleport hook serves is kept where that host-less hook can read it.
    fn entity_tick_pre(
        &self,
        host: &mut dyn ServerHost,
        event: &mut EntityTickPreEvent<'_>,
    ) -> Flow {
        spawner::on_entity_tick_pre(host, event)
    }

    /// An enderman or shulker is about to teleport on its own: a movable one
    /// is refused (`ASEvents.dumbMobsCantTeleport`).
    fn ender_entity_teleport(
        &self,
        context: &dyn LoopContext,
        event: &mut EnderEntityTeleportEvent<'_>,
    ) -> Flow {
        spawner::on_ender_entity_teleport(context, event)
    }

    /// A `/tp` or `/teleport` is about to move an entity: a movable mob stays.
    fn teleport_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut TeleportCommandEvent<'_>,
    ) -> Flow {
        spawner::on_teleport_command(host, event)
    }

    /// `/spreadplayers` is about to move an entity: a movable mob stays.
    fn spread_players_teleport(
        &self,
        host: &mut dyn ServerHost,
        event: &mut SpreadPlayersTeleportEvent<'_>,
    ) -> Flow {
        spawner::on_spread_players_teleport(host, event)
    }

    /// A cube mob is about to split: a movable no-AI parent's children are
    /// recorded so their joins can be stamped (`ASEvents.split`).
    fn mob_split(&self, host: &mut dyn ServerHost, event: &mut MobSplitEvent<'_>) -> Flow {
        spawner::on_mob_split(host, event)
    }

    /// An entity joined a level: a split child of a movable parent gets the flag.
    fn entity_join_level(
        &self,
        host: &mut dyn ServerHost,
        event: &mut EntityJoinLevelEvent<'_>,
    ) -> Flow {
        spawner::on_entity_join_level(host, event)
    }
}
