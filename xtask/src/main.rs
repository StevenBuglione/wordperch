//! Workspace tasks. Run them through `tools/dev/cargo xtask <task>`.
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool reports on its own streams"
)]

mod deps;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(about = "WordPerch workspace tasks")]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Refuse dependencies that cross the workspace's layer boundaries (docs/v2.0/platform/rust-server.md).
    DepsCheck,
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().task {
        Task::DepsCheck => deps::check(),
    }
}
