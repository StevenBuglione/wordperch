extern crate self as wordperch_contract;

pub mod contract;
pub mod operations;
pub mod types;
pub mod wire;

use workspace_hack as _;

#[must_use]
pub fn openapi() -> wire::Value {
    contract::document(&operations::paths(), &operations::websockets(), types::register_all)
}
