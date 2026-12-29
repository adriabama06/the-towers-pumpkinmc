//! Block protection for the waiting area and both cages while the game is enabled.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority, Server,
    events::{
        BlockBreakEvent, BlockBurnEvent, BlockDamageEvent, BlockDestroyEvent, BlockDispenseEvent,
        BlockExplodeEvent, BlockFadeEvent, BlockFormEvent, BlockFromToEvent, BlockGrowEvent,
        BlockIgniteEvent, BlockPhysicsEvent, BlockPistonExtendEvent, BlockPistonRetractEvent,
        BlockPlaceEvent, BlockRedstoneEvent, EntityExplodeEvent, EventHandler, EventRef,
        PlayerBucketEmptyEvent, PlayerBucketFillEvent, PlayerInteractEvent, SignChangeEvent,
        SpongeAbsorbEvent, TntPrimeEvent,
    },
};

use crate::{geometry::BlockPos, state::PluginState};

use super::rules::is_protected_position;

/// Cancels block changes inside protected areas while the game is enabled.
pub(super) struct BlockProtectionHandler {
    state: Arc<PluginState>,
}

impl BlockProtectionHandler {
    pub(super) fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }
}

fn is_protected(state: &PluginState, pos: BlockPos) -> bool {
    let config = state.config.read().expect("config lock poisoned");

    is_protected_position(&config, pos)
}

macro_rules! protect_block_pos_event {
    ($($event:ty),* $(,)?) => {
        $(
            impl EventHandler<$event> for BlockProtectionHandler {
                async fn handle(&self, _server: Server, event: EventRef<'_, $event>) {
                    let Ok(data) = event.get() else {
                        return;
                    };

                    let pos = BlockPos::new(data.block_pos.x, data.block_pos.y, data.block_pos.z);

                    if is_protected(&self.state, pos) {
                        let _ = event.update(|event| event.cancelled = true);
                    }
                }
            }
        )*
    };
}

protect_block_pos_event!(
    BlockBreakEvent,
    BlockBurnEvent,
    BlockDamageEvent,
    BlockDestroyEvent,
    BlockDispenseEvent,
    BlockFadeEvent,
    BlockFormEvent,
    BlockGrowEvent,
    BlockIgniteEvent,
    BlockPlaceEvent,
    BlockRedstoneEvent,
    PlayerBucketEmptyEvent,
    PlayerBucketFillEvent,
    SignChangeEvent,
    SpongeAbsorbEvent,
    TntPrimeEvent,
);

impl EventHandler<PlayerInteractEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let Some(clicked) = data.clicked_pos else {
            return;
        };

        let pos = BlockPos::new(clicked.x, clicked.y, clicked.z);

        if is_protected(&self.state, pos) {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<BlockFromToEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockFromToEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let from = BlockPos::new(data.from_pos.x, data.from_pos.y, data.from_pos.z);
        let to = BlockPos::new(data.to_pos.x, data.to_pos.y, data.to_pos.z);

        if is_protected(&self.state, from) || is_protected(&self.state, to) {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<BlockPhysicsEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPhysicsEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let pos = BlockPos::new(data.block_pos.x, data.block_pos.y, data.block_pos.z);
        let changed = BlockPos::new(data.changed_pos.x, data.changed_pos.y, data.changed_pos.z);

        if is_protected(&self.state, pos) || is_protected(&self.state, changed) {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<BlockExplodeEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockExplodeEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let origin = BlockPos::new(data.block_pos.x, data.block_pos.y, data.block_pos.z);
        let affects_protected = is_protected(&self.state, origin)
            || data
                .affected_blocks
                .iter()
                .any(|pos| is_protected(&self.state, BlockPos::new(pos.x, pos.y, pos.z)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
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
            .any(|pos| is_protected(&self.state, BlockPos::new(pos.x, pos.y, pos.z)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<BlockPistonExtendEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonExtendEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let piston = BlockPos::new(data.block_pos.x, data.block_pos.y, data.block_pos.z);
        let affects_protected = is_protected(&self.state, piston)
            || data
                .blocks
                .iter()
                .any(|pos| is_protected(&self.state, BlockPos::new(pos.x, pos.y, pos.z)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<BlockPistonRetractEvent> for BlockProtectionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonRetractEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let piston = BlockPos::new(data.block_pos.x, data.block_pos.y, data.block_pos.z);
        let affects_protected = is_protected(&self.state, piston)
            || data
                .blocks
                .iter()
                .any(|pos| is_protected(&self.state, BlockPos::new(pos.x, pos.y, pos.z)));

        if affects_protected {
            let _ = event.update(|event| event.cancelled = true);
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
        BlockBurnEvent,
        BlockDamageEvent,
        BlockDestroyEvent,
        BlockDispenseEvent,
        BlockExplodeEvent,
        BlockFadeEvent,
        BlockFormEvent,
        BlockFromToEvent,
        BlockGrowEvent,
        BlockIgniteEvent,
        BlockPhysicsEvent,
        BlockPistonExtendEvent,
        BlockPistonRetractEvent,
        BlockPlaceEvent,
        BlockRedstoneEvent,
        EntityExplodeEvent,
        PlayerBucketEmptyEvent,
        PlayerBucketFillEvent,
        PlayerInteractEvent,
        SignChangeEvent,
        SpongeAbsorbEvent,
        TntPrimeEvent,
    );
}
