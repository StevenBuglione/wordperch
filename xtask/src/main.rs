#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool reports on its own streams"
)]

mod comments;
mod contract;
mod dart;
mod lints;
mod new_domain;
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
    NewDomain {
        name: String,
    },
    Contract {
        #[arg(long)]
        check: bool,
        #[arg(long, value_name = "FILE")]
        equivalent: Option<PathBuf>,
    },
    Dart {
        #[arg(long)]
        check: bool,
    },
    SqlCheck,
    Comments {
        #[arg(long)]
        strip: bool,
    },
    Lints {
        #[arg(long)]
        record: bool,
    },
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().task {
        Task::NewDomain { name } => new_domain::run(&name),
        Task::Contract { check, equivalent } => contract::run(check, equivalent.as_deref()),
        Task::Dart { check } => dart::run(check),
        Task::SqlCheck => sql::check(),
        Task::Comments { strip } => comments::run(strip),
        Task::Lints { record } => lints::run(record),
    }
}
