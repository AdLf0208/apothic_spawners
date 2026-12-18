//! Apothic Spawners for Horizon — one flat SDK package (mod API 0.2).
//!
//! A clean-room Rust rewrite of [Apothic Spawners](https://github.com/Shadows-of-Fire/Apothic-Spawners)
//! 2.0.1 (MIT). Re-cut 2026-12-18 from the retired `.hnmod` + `mixins/` bundle
//! to the SDK-v2 format at pin `7ec3f5b`: the behaviour is this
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
//! Licence: the code is MIT (upstream), but the carried assets are All Rights
//! Reserved upstream, so this is local-only forever and never published.
use mod_api::{
    self, BlockDropsEvent, ExplosionDetonateEvent, Flow, Hooks, HostSide, LevelHost,
    LevelTickPostEvent, Registrar, RegistrationContext, ServerHost,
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
}
