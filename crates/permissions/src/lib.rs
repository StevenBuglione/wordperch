use workspace_hack as _;

mod engine;

use wordperch_permissions_api::Ask;

#[derive(Debug, Clone, Copy, Default)]
pub struct Permissions;

impl wordperch_permissions_api::Permissions for Permissions {
    fn ready() -> Result<(), String> {
        engine::ready()
    }

    fn allows(ask: &Ask<'_>) -> bool {
        engine::allows(ask)
    }
}
