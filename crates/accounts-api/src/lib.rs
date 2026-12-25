use workspace_hack as _;

pub mod admin_trust;
pub mod agent_requests;
pub mod attempts;
#[cfg(feature = "contract")]
pub mod contract;
pub mod devices;
pub mod display;
pub mod household;
pub mod identity;
pub mod kavita;
pub mod keys;
pub mod local;
pub mod oidc;
pub mod oidc_sign_in;
pub mod outside;
pub mod owner;
pub mod owner_readers;
pub mod passkeys;
pub mod permissions;
pub mod provider_sessions;
pub mod reader;
pub mod reading_apps;
pub mod redeemed;
pub mod standing;
pub mod upstream;
pub mod vault;

use wordperch_core::db::Db;

pub trait Common<D: Db> {
    fn token_shaped(token: &str) -> bool;
}
