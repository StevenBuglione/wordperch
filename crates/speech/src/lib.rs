use workspace_hack as _;

mod choices;
mod endpoint;

pub use endpoint::{Endpoint, MODEL};

#[derive(Debug, Clone, Copy, Default)]
pub struct Speech;
