//! The `wordperch` binary: command line, configuration from the `WORDPERCH_*` environment, wiring and,
//! until the switchover, the supervised Kotlin child.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

mod kotlin;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};
use tokio::sync::watch;
use wordperch_http::{FrontDoor, Release, Upstream};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The release line shared by every WordPerch component, maintained by Release Please.
const VERSION: &str = include_str!("../../../gradle/wordperch-version.txt");

mod release {
    include!(concat!(env!("OUT_DIR"), "/release.rs"));
}

/// WordPerch server. Without a command it serves; every command runs on the Kotlin server until the switchover.
#[derive(Parser)]
#[command(name = "wordperch", version = VERSION.trim(), about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// `relay`, `admin claim|recover|init-key`, `agents check` and `backup ...`, run by the Kotlin server.
    #[command(external_subcommand)]
    Kotlin(Vec<OsString>),
}

/// The settings the Kotlin server reads too, with its defaults.
struct Settings {
    kotlin: PathBuf,
    bind: SocketAddr,
    base: String,
    web: PathBuf,
}

impl Settings {
    fn from_env() -> anyhow::Result<Self> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let kotlin = var("WORDPERCH_KOTLIN_SERVER")
            .map(PathBuf::from)
            .context("set WORDPERCH_KOTLIN_SERVER to the Kotlin server's bin/wordperch")?;
        let port: u16 = var("WORDPERCH_PORT")
            .as_deref()
            .unwrap_or("8785")
            .parse()
            .context("WORDPERCH_PORT")?;
        let address = var("WORDPERCH_BIND_ADDRESS").unwrap_or_else(|| "127.0.0.1".into());
        let bind = format!("{address}:{port}")
            .parse()
            .or_else(|_| format!("[{address}]:{port}").parse())
            .context("WORDPERCH_BIND_ADDRESS")?;
        let base = var("WORDPERCH_BASE_PATH").unwrap_or_default();
        if !base.is_empty() && (!base.starts_with('/') || base.ends_with('/')) {
            bail!("WORDPERCH_BASE_PATH must start with / and not end with one");
        }
        let web = std::path::absolute(var("WORDPERCH_WEB_DIR").unwrap_or_else(|| "web".into()))?;
        Ok(Self {
            kotlin,
            bind,
            base,
            web,
        })
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_env("WORDPERCH_LOG").unwrap_or_else(|_| "info".into()))
        .with_writer(std::io::stderr)
        .init();
    let settings = Settings::from_env()?;
    if let Some(Command::Kotlin(args)) = cli.command {
        return Err(kotlin::exec_command(&settings.kotlin, &args));
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(serve(settings))
}

async fn serve(settings: Settings) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(settings.bind)
        .await
        .with_context(|| format!("could not listen on {}", settings.bind))?;
    let child = kotlin::Kotlin {
        program: settings.kotlin,
        port: free_port()?,
        public_port: settings.bind.port(),
        boot_id: random_hex(16)?,
        secret: random_hex(32)?,
    };
    let (ready_tx, ready) = watch::channel(false);
    let (stop_tx, stop) = watch::channel(false);
    let port = child.port;
    let supervisor = tokio::spawn(child.supervise(ready_tx, stop));
    let release = Release {
        version: VERSION.trim().to_owned(),
        build: release::BUILD,
        changelog: release::CHANGELOG.map(str::to_owned),
    };
    let app = wordperch_http::router(FrontDoor {
        base: settings.base,
        web: settings.web,
        release,
        upstream: Upstream::new(port, ready),
    });
    tracing::info!(address = %settings.bind, "WordPerch is listening");
    let (closing_tx, mut closing) = watch::channel(false);
    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        shutdown_signal().await;
        let _ = closing_tx.send(true);
    });
    let server = tokio::spawn(async move { server.await });
    // Streams and WebSockets can stay open indefinitely, so draining is limited to ten seconds.
    let _ = closing.wait_for(|closing| *closing).await;
    tracing::info!("stopping");
    let _ = tokio::time::timeout(Duration::from_secs(10), server).await;
    stop_tx.send_replace(true);
    supervisor.await?;
    Ok(())
}

async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let (Ok(mut terminate), Ok(mut interrupt)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt()))
    else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
}

/// A loopback port nothing listens on now, for the Kotlin child.
fn free_port() -> anyhow::Result<u16> {
    Ok(std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

fn random_hex(bytes: usize) -> anyhow::Result<String> {
    let mut buffer = vec![0; bytes];
    getrandom::fill(&mut buffer).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(buffer.iter().fold(String::with_capacity(bytes * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    }))
}
