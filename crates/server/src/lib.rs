use workspace_hack as _;

#[derive(Debug, Clone, Copy, Default)]
pub struct Wired;

impl wordperch_http::Services for Wired {
    type Jobs = wordperch_jobs::Jobs;
}
