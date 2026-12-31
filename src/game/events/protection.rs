//! Block protection for the game area boundaries, waiting area and both cages.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority, Server,
    events::{
        BlockBreakEvent, BlockBrushEvent, BlockBurnEvent, BlockDamageEvent, BlockDestroyEvent,
        BlockDispenseArmorEvent, BlockDispenseEvent, BlockDispenseLootEvent, BlockExplodeEvent,
        BlockFadeEvent, BlockFertilizeEvent, BlockFormEvent, BlockFromToEvent, BlockGrowEvent,
        BlockIgniteEvent, BlockMultiPlaceEvent, BlockPhysicsEvent, BlockPistonExtendEvent,
        BlockPistonRetractEvent, BlockPlaceEvent, BlockRedstoneEvent, BlockSpreadEvent,
        EntityBlockFormEvent, EntityExplodeEvent, EventHandler, EventRef, FluidLevelChangeEvent,
        LeavesDecayEvent, PlayerBucketEmptyEvent, PlayerBucketFillEvent, PlayerInteractEvent,
        SignChangeEvent, SpongeAbsorbEvent, TntPrimeEvent,
    },
};

use crate::{geometry::Vec3, state::PluginState};

use super::super::rules::is_protected_position;

/// Cancels block changes inside protected areas while the game is enabled.
pub(super) struct BlockProtectionHandler {
    state: Arc<PluginState>,
}

impl BlockProtectionHandler {
    pub(super) fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }
}

fn is_protected(state: &PluginState, pos: Vec3<i32>) -> bool {
    let config = state.config.read().expect("config lock poisoned");

    is_protected_position(&config, pos)
}

fn api_block_pos(pos: pumpkin_plugin_api::common::BlockPos) -> Vec3<i32> {
    Vec3::<i32>::new(pos.x, pos.y, pos.z)
}

fn pos_with_neighbors(pos: Vec3<i32>) -> [Vec3<i32>; 7] {
    [
        pos,
        Vec3::new(pos.x + 1, pos.y, pos.z),
        Vec3::new(pos.x - 1, pos.y, pos.z),
        Vec3::new(pos.x, pos.y + 1, pos.z),
        Vec3::new(pos.x, pos.y - 1, pos.z),
        Vec3::new(pos.x, pos.y, pos.z + 1),
        Vec3::new(pos.x, pos.y, pos.z - 1),
    ]
}

macro_rules! protect_block_pos_event {
    ($($event:ty),* $(,)?) => {
        $(
            impl EventHandler<$event> for BlockProtectionHandler {
                async fn handle(&self, _server: Server, event: EventRef<'_, $event>) {
                    let Ok(data) = event.get() else {
                        return;
                    };

                    let pos = api_block_pos(data.block_pos);

                    if is_protected(&self.state, pos) {
                        let _ = event.update(|event| event.cancelled = true);
                    } else if !data.cancelled {
                        self.state.matches.record_dirty_block(pos);
                    }
                }
            }
        )*
    };
}

macro_rules! protect_block_pos_with_neighbors_event {
    ($($event:ty),* $(,)?) => {
        $(
            impl EventHandler<$event> for BlockProtectionHandler {
                async fn handle(&self, _server: Server, event: EventRef<'_, $event>) {
                    let Ok(data) = event.get() else {
                        return;
                    };

                    let pos = api_block_pos(data.block_pos);

                    if is_protected(&self.state, pos) {
                        let _ = event.update(|event| event.cancelled = true);
                    } else if !data.cancelled {
                        self.state
                            .matches
                            .record_dirty_blocks(pos_with_neighbors(pos));
                    }
                }
            }
        )*
    };
}

protect_block_pos_event!(
    BlockBreakEvent,
    BlockBrushEvent,
    BlockBurnEvent,
    BlockDestroyEvent,
    BlockDispenseArmorEvent,
    BlockDispenseEvent,
    BlockDispenseLootEvent,
    BlockFadeEvent,
    BlockFormEvent,
    BlockGrowEvent,
    BlockIgniteEvent,
    BlockPlaceEvent,
    BlockRedstoneEvent,
    EntityBlockFormEvent,
    FluidLevelChangeEvent,
    LeavesDecayEvent,
    SignChangeEvent,
    SpongeAbsorbEvent,
    TntPrimeEvent,
);

protect_block_pos_with_neighbors_event!(PlayerBucketEmptyEvent, PlayerBucketFillEvent);

impl EventHandler<BlockDamageEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockDamageEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        if is_protected(&self.state, api_block_pos(data.block_pos)) {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<PlayerInteractEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let Some(clicked) = data.clicked_pos else {
            return;
        };

        let pos = api_block_pos(clicked);

        if is_protected(&self.state, pos) {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_block(pos);
        }
    }
}

impl EventHandler<BlockFromToEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockFromToEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let from = api_block_pos(data.from_pos);
        let to = api_block_pos(data.to_pos);

        if is_protected(&self.state, from) || is_protected(&self.state, to) {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks([from, to]);
        }
    }
}

impl EventHandler<BlockPhysicsEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPhysicsEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let pos = api_block_pos(data.block_pos);
        let changed = api_block_pos(data.changed_pos);

        if is_protected(&self.state, pos) || is_protected(&self.state, changed) {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks([pos, changed]);
        }
    }
}

impl EventHandler<BlockExplodeEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockExplodeEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let origin = api_block_pos(data.block_pos);
        let affects_protected = is_protected(&self.state, origin)
            || data
                .affected_blocks
                .iter()
                .any(|pos| is_protected(&self.state, api_block_pos(*pos)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks(
                std::iter::once(origin).chain(data.affected_blocks.into_iter().map(api_block_pos)),
            );
        }
    }
}

impl EventHandler<EntityExplodeEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityExplodeEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let affects_protected = data
            .affected_blocks
            .iter()
            .any(|pos| is_protected(&self.state, api_block_pos(*pos)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state
                .matches
                .record_dirty_blocks(data.affected_blocks.into_iter().map(api_block_pos));
        }
    }
}

impl EventHandler<BlockPistonExtendEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonExtendEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let piston = api_block_pos(data.block_pos);
        let affects_protected = is_protected(&self.state, piston)
            || data
                .blocks
                .iter()
                .any(|pos| is_protected(&self.state, api_block_pos(*pos)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks(
                std::iter::once(piston)
                    .chain(data.blocks.into_iter().map(api_block_pos))
                    .flat_map(pos_with_neighbors),
            );
        }
    }
}

impl EventHandler<BlockPistonRetractEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonRetractEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let piston = api_block_pos(data.block_pos);
        let affects_protected = is_protected(&self.state, piston)
            || data
                .blocks
                .iter()
                .any(|pos| is_protected(&self.state, api_block_pos(*pos)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks(
                std::iter::once(piston)
                    .chain(data.blocks.into_iter().map(api_block_pos))
                    .flat_map(pos_with_neighbors),
            );
        }
    }
}

impl EventHandler<BlockSpreadEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockSpreadEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let source = api_block_pos(data.source_pos);
        let target = api_block_pos(data.target_pos);

        if is_protected(&self.state, source) || is_protected(&self.state, target) {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks([source, target]);
        }
    }
}

impl EventHandler<BlockFertilizeEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockFertilizeEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let origin = api_block_pos(data.block_pos);
        let affects_protected = is_protected(&self.state, origin)
            || data
                .changed_blocks
                .iter()
                .any(|(pos, _)| is_protected(&self.state, api_block_pos(*pos)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks(
                std::iter::once(origin).chain(
                    data.changed_blocks
                        .into_iter()
                        .map(|(pos, _)| api_block_pos(pos)),
                ),
            );
        }
    }
}

impl EventHandler<BlockMultiPlaceEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockMultiPlaceEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let affects_protected = data
            .placed_blocks
            .iter()
            .any(|(pos, _)| is_protected(&self.state, api_block_pos(*pos)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        } else if !data.cancelled {
            self.state.matches.record_dirty_blocks(
                data.placed_blocks
                    .into_iter()
                    .map(|(pos, _)| api_block_pos(pos)),
            );
        }
    }
}

/// Registers all block protection event handlers.
pub(super) fn register(context: &Context, state: &Arc<PluginState>) {
    macro_rules! register_protection {
        ($($event:ty),* $(,)?) => {
            $(
                context.register_event_handler::<$event, _>(
                    BlockProtectionHandler::new(Arc::clone(state)),
                    EventPriority::Normal,
                    true,
                );
            )*
        };
    }

    register_protection!(
        BlockBreakEvent,
        BlockBrushEvent,
        BlockBurnEvent,
        BlockDamageEvent,
        BlockDestroyEvent,
        BlockDispenseArmorEvent,
        BlockDispenseEvent,
        BlockDispenseLootEvent,
        BlockExplodeEvent,
        BlockFadeEvent,
        BlockFertilizeEvent,
        BlockFormEvent,
        BlockFromToEvent,
        BlockGrowEvent,
        BlockIgniteEvent,
        BlockMultiPlaceEvent,
        BlockPhysicsEvent,
        BlockPistonExtendEvent,
        BlockPistonRetractEvent,
        BlockPlaceEvent,
        BlockRedstoneEvent,
        BlockSpreadEvent,
        EntityBlockFormEvent,
        EntityExplodeEvent,
        FluidLevelChangeEvent,
        LeavesDecayEvent,
        PlayerBucketEmptyEvent,
        PlayerBucketFillEvent,
        PlayerInteractEvent,
        SignChangeEvent,
        SpongeAbsorbEvent,
        TntPrimeEvent,
    );
}
