//! Command handlers and their registration helpers.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context,
    permission::{Permission, PermissionDefault},
};

use crate::state::PluginState;

pub mod join;
pub mod towers;

/// Registers all command permissions and commands.
pub async fn register(
    context: &Context,
    state: Arc<PluginState>,
) -> pumpkin_plugin_api::Result<()> {
    context.register_permission(&Permission {
        node: towers::PERMISSION_NODE.into(),
        description: "Allows running the /towers command".into(),
        default: PermissionDefault::Allow,
        children: Vec::new(),
    })?;

    context.register_permission(&Permission {
        node: join::PERMISSION_NODE.into(),
        description: "Allows joining a team with /join".into(),
        default: PermissionDefault::Allow,
        children: Vec::new(),
    })?;

    context
        .register_command(
            towers::command(Arc::clone(&state)),
            towers::PERMISSION_NODE.to_string(),
        )
        .await;

    context
        .register_command(join::command(state), join::PERMISSION_NODE.to_string())
        .await;

    Ok(())
}
