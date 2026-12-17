//! The `wordperch` binary: command line, configuration from the `WORDPERCH_*` environment, wiring and,
//! until the switchover, the supervised Kotlin child.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

use clap::Parser;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The release line shared by every WordPerch component, maintained by Release Please.
const VERSION: &str = include_str!("../../../gradle/wordperch-version.txt");

/// WordPerch server.
#[derive(Parser)]
#[command(name = "wordperch", version = VERSION.trim(), about)]
struct Cli {}

fn main() -> anyhow::Result<()> {
    let _cli = Cli::parse();
    anyhow::bail!("the Rust server is not ready yet; run the Kotlin server (see docs/v2.0/platform/rust-server.md)")
}
