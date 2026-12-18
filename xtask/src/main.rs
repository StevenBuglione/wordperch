//! Workspace tasks. Run them through `tools/dev/cargo xtask <task>`.
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool reports on its own streams"
)]

mod contract;
mod dart;
mod deps;
mod processes;
mod sql;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(about = "WordPerch workspace tasks")]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Refuse dependencies that cross the workspace's layer boundaries (docs/v2.0/platform/rust-server.md), and
    /// host process launchers outside the two fixed programs the server starts (no agent runs outside its sandbox).
    DepsCheck,
    /// Write contracts/v2/setup.openapi.json from the Rust wire types.
    Contract {
        /// Fail if the file isn't what the Rust types describe, without writing it.
        #[arg(long)]
        check: bool,
        /// Instead, compare what the Rust types describe with another contract, ignoring formatting.
        #[arg(long, value_name = "FILE")]
        equivalent: Option<PathBuf>,
    },
    /// Generate the Flutter app's API client (apps/flutter/lib/data/api) from the contract.
    Dart {
        /// Fail if the generated client is out of date, without writing it.
        #[arg(long)]
        check: bool,
    },
    /// Prepare every SQL statement written in the workspace's shipped Rust code against a freshly migrated database.
    SqlCheck,
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().task {
        Task::DepsCheck => deps::check().and(processes::check()),
        Task::Contract { check, equivalent } => contract::run(check, equivalent.as_deref()),
        Task::Dart { check } => dart::run(check),
        Task::SqlCheck => sql::check(),
    }
}
