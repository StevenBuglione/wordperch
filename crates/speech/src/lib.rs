use workspace_hack as _;

mod choices;
mod endpoint;
mod receipts;

pub use endpoint::{Endpoint, MODEL};

#[derive(Debug, Clone, Copy, Default)]
pub struct Speech;
