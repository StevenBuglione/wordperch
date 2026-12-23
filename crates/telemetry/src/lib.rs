use workspace_hack as _;

mod file;
mod otlp;
mod records;
mod settings;
mod words;

pub use records::{Kept, RecordsError};
pub use settings::Telemetry;
