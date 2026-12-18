//! The `wordperch` binary: command line, configuration from the `WORDPERCH_*` environment, and the server.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

mod commands;
mod relay;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};
use tokio::sync::watch;
use wordperch_http::api::ApiConfig;
use wordperch_http::{FrontDoor, Release};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The release line shared by every WordPerch component, maintained by Release Please.
const VERSION: &str = include_str!("../../../gradle/wordperch-version.txt");

mod release {
    include!(concat!(env!("OUT_DIR"), "/release.rs"));
}

/// WordPerch server. Without a command it serves.
#[derive(Parser)]
#[command(name = "wordperch", version = VERSION.trim(), about, disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// The WebAssembly plugins the server runs (M9).
    Plugins {
        #[command(subcommand)]
        action: Plugins,
    },
    /// The command lines ported from the Kotlin server (`commands.rs`): `admin ...`, `backup ...`, `agents check` and
    /// `relay`, and any other command line answered with Kotlin's usage.
    #[command(external_subcommand)]
    Line(Vec<OsString>),
}

#[derive(Subcommand)]
enum Plugins {
    /// Installs a WebAssembly plugin and grants it exactly the permissions it requests, with the server stopped. A
    /// package already installed with those grants is left as it is.
    Install {
        /// The plugin package (`.wasm`).
        file: PathBuf,
        /// Every permission the plugin requests, separated by commas.
        #[arg(long, value_delimiter = ',')]
        grant: Vec<String>,
    },
}

/// The server's settings, as the Kotlin server read them, with its defaults. Commands read none of them.
struct Settings {
    bind: SocketAddr,
    base: String,
    web: PathBuf,
    api: ApiConfig,
}

impl Settings {
    fn from_env() -> anyhow::Result<Self> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let port = port(&var)?;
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
            bind,
            base,
            web,
            api: api_config(&var, port)?,
        })
    }
}

fn port(var: &impl Fn(&str) -> Option<String>) -> anyhow::Result<u16> {
    var("WORDPERCH_PORT")
        .as_deref()
        .unwrap_or("8785")
        .parse()
        .context("WORDPERCH_PORT")
}

/// The installation's settings, read as Kotlin read the same variables.
fn api_config(var: &impl Fn(&str) -> Option<String>, port: u16) -> anyhow::Result<ApiConfig> {
    let state = std::path::absolute(var("WORDPERCH_STATE_DIR").unwrap_or_else(|| "data/state".into()))?;
    let assets = std::path::absolute(var("WORDPERCH_ASSETS_DIR").unwrap_or_else(|| "data/assets".into()))?;
    // The local port is the port unless one is set, as Kotlin's front door gave it.
    let local: u16 = var("WORDPERCH_LOCAL_PORT")
        .map_or(Ok(port), |p| p.parse())
        .context("WORDPERCH_LOCAL_PORT")?;
    let mut origins = vec![format!("http://127.0.0.1:{local}"), format!("http://localhost:{local}")];
    let public = std::env::var("WORDPERCH_PUBLIC_ORIGIN").unwrap_or_default();
    let public = public.trim();
    let public = public.strip_suffix('/').unwrap_or(public);
    if !public.is_empty() {
        origins.push(public.to_owned());
    }
    let raw = |name: &str| std::env::var(name).ok();
    let base = raw("WORDPERCH_BASE_PATH").unwrap_or_default();
    let identity = wordperch_accounts::identity::Environment::read(&raw, &origins, public, &base, local)
        .map_err(anyhow::Error::msg)
        .context("the identity provider's settings")?;
    let plugins = plugins_folder(var("WORDPERCH_PLUGINS_DIR"), &state);
    let backups = match var("WORDPERCH_BACKUP_DIR") {
        Some(dir) => std::path::absolute(dir)?,
        None => state.join("backups"),
    };
    Ok(ApiConfig {
        state,
        assets,
        backups,
        origins,
        identity,
        key_file: var("WORDPERCH_KEY_FILE").map(PathBuf::from),
        kavita_url: var("WORDPERCH_KAVITA_URL").filter(|v| !v.trim().is_empty()),
        kavita_ca: var("WORDPERCH_KAVITA_CA_FILE")
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from),
        admit_readers: var("WORDPERCH_ALLOW_READER_ADMISSION").is_some_and(|v| v == "true"),
        catalog_page_size: var("WORDPERCH_CATALOG_PAGE_SIZE")
            .and_then(|v| v.parse::<i32>().ok())
            .map_or(30, |n| n.clamp(1, 100).unsigned_abs()),
        boot: random_hex(16)?,
        push: wordperch_http::PushOptions::read(&raw, public).map_err(anyhow::Error::msg)?,
        push_round: wordperch_http::push_round_every(&raw).map_err(anyhow::Error::msg)?,
        automation: wordperch_http::AutomationOptions::read(&raw),
        intelligence: wordperch_http::api::Intelligence {
            ai_providers: var("WORDPERCH_AI_PROVIDERS").is_some_and(|v| v.split(',').any(|p| !p.trim().is_empty())),
            comparisons: var("WORDPERCH_MODEL_COMPARISON").as_deref() == Some("true"),
        },
        ai: wordperch_http::AiOptions::read(&raw),
        plugins: wordperch_http::api::Plugins { folder: plugins },
    })
}

/// Kotlin's `Path(WORDPERCH_PLUGINS_DIR ?: <state>/plugins).toAbsolutePath().normalize()`.
fn plugins_folder(set: Option<String>, state: &std::path::Path) -> PathBuf {
    use std::path::Component;
    let folder = set.map_or_else(|| state.join("plugins"), PathBuf::from);
    let folder = std::path::absolute(&folder).unwrap_or(folder);
    let mut out = PathBuf::new();
    for part in folder.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn main() -> anyhow::Result<()> {
    // Every rustls connection uses ring: aws-lc-rs isn't allowed by cargo deny. Clients that bring their own TLS
    // settings name it too; this covers those that don't.
    #[expect(deprecated, reason = "ring is the provider the workspace allows")]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cli = Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_env("WORDPERCH_LOG").unwrap_or_else(|_| "info".into()))
        .with_writer(std::io::stderr)
        .init();
    match cli.command {
        // Commands read no server setting (M10 slices S2a, S2b).
        Some(Command::Line(args)) => commands::run(commands::Line::parse(&args)),
        Some(Command::Plugins {
            action: Plugins::Install { file, grant },
        }) => install_plugin(&file, &grant),
        None => {
            let settings = Settings::from_env()?;
            migrate_store();
            // Kotlin's `requireReaderClient`, before anything starts.
            wordperch_http::require_reader_client(&settings.web, voice_trial()).map_err(anyhow::Error::msg)?;
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(serve(settings))
        }
    }
}

/// Kotlin's `voiceTrial`: `WORDPERCH_VOICE_TRIAL=1` on an explicit `127.0.0.1`, for a server that is only the
/// loopback's (`standaloneLoopback`: no public origin or base path, and the local port is the port).
fn voice_trial() -> bool {
    let env = |name: &str| std::env::var(name).ok();
    let port = |name: &str| env(name).unwrap_or_else(|| "8785".into()).parse::<u16>().ok();
    env("WORDPERCH_VOICE_TRIAL").as_deref() == Some("1")
        && env("WORDPERCH_BIND_ADDRESS").as_deref() == Some("127.0.0.1")
        && env("WORDPERCH_PUBLIC_ORIGIN").is_none_or(|origin| {
            let origin = origin.trim();
            origin.strip_suffix('/').unwrap_or(origin).trim().is_empty()
        })
        && env("WORDPERCH_BASE_PATH").unwrap_or_default().is_empty()
        && port("WORDPERCH_LOCAL_PORT").is_some_and(|local| Some(local) == port("WORDPERCH_PORT"))
}

/// The database's start-up, Kotlin's `Store` in Rust (M10 slice S1): `wordperch_store::migrate` creates or upgrades
/// the database, writing Flyway's history as Flyway would (so the archived Kotlin server can still reopen it), and
/// makes the installation row. A database it must refuse ends the command as Kotlin ended it: the reason and exit
/// code 1, before anything listens.
#[expect(clippy::print_stderr, reason = "a refusal is printed as Kotlin's main prints it")]
fn migrate_store() {
    let migrated = wordperch_store::Folders::from_env()
        .map_err(|error| error.to_string())
        .and_then(|folders| {
            wordperch_store::migrate(&folders.state, &folders.assets).map_err(|error| error.to_string())
        });
    match migrated {
        Ok(migrated) => {
            let version = migrated
                .version
                .as_ref()
                .map_or("none", wordperch_store::SchemaVersion::as_str);
            if migrated.restored {
                tracing::warn!("put back the database from before an interrupted upgrade");
            }
            tracing::info!(version, applied = migrated.applied, "the database is at its schema");
        }
        Err(problem) => {
            eprintln!("WordPerch could not start or run the command: {problem}");
            std::process::exit(1)
        }
    }
}

/// `wordperch plugins install`: the Preview's release command installs the plugins it ships this way, with the
/// server stopped. It reads only the installation's settings, and migrates the database first.
#[expect(
    clippy::print_stdout,
    reason = "the command's answer, for the release command to show"
)]
fn install_plugin(file: &std::path::Path, grants: &[String]) -> anyhow::Result<()> {
    let bytes = std::fs::read(file).with_context(|| format!("could not read {}", file.display()))?;
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let api = api_config(&var, port(&var)?)?;
    migrate_store();
    let installed = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(wordperch_http::api::install_plugin(&api, bytes, grants))
        .map_err(anyhow::Error::msg)?;
    println!("{installed}");
    Ok(())
}

async fn serve(settings: Settings) -> anyhow::Result<()> {
    // The AI tasks and containers the last start left are swept, and the agent host started, before anything
    // listens (#268).
    let startup = wordperch_http::api::Startup::before_serving(&settings.api).await;
    let listener = tokio::net::TcpListener::bind(settings.bind)
        .await
        .with_context(|| format!("could not listen on {}", settings.bind))?;
    let release = Release {
        version: VERSION.trim().to_owned(),
        build: release::BUILD,
        changelog: release::CHANGELOG.map(str::to_owned),
    };
    let (app, closer) = wordperch_http::serving(FrontDoor {
        base: settings.base,
        web: settings.web,
        release,
        api: settings.api,
        startup,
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
    closer.close().await;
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

fn random_hex(bytes: usize) -> anyhow::Result<String> {
    let mut buffer = vec![0; bytes];
    getrandom::fill(&mut buffer).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(buffer.iter().fold(String::with_capacity(bytes * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command line but `plugins` reaches Kotlin's matching, `help` included.
    #[test]
    fn command_lines_reach_kotlins_matching() {
        for line in [
            &["agents", "check"][..],
            &["help"],
            &["backup", "verify", "s"],
            &["nothing"],
        ] {
            let cli = Cli::try_parse_from(std::iter::once("wordperch").chain(line.iter().copied())).unwrap();
            assert!(
                matches!(cli.command, Some(Command::Line(ref args)) if args.len() == line.len()),
                "{line:?}"
            );
        }
    }

    /// Each start has its own boot ID, which Kotlin's `BootId` would have taken as it is (16 to 128 of
    /// `A-Za-z0-9_-`).
    #[test]
    fn every_start_has_its_own_boot_id() {
        let config = |_: &str| None;
        let boot = api_config(&config, 8785).unwrap().boot;
        assert!((16..=128).contains(&boot.len()));
        assert!(
            boot.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        );
        assert_ne!(api_config(&config, 8785).unwrap().boot, boot);
    }

    #[test]
    fn the_plugins_folder_is_read_as_kotlin_reads_it() {
        let state = std::path::absolute("state").unwrap();
        assert_eq!(plugins_folder(None, &state), state.join("plugins"));
        assert_eq!(
            plugins_folder(Some("/srv/wordperch/./x/../plugins".into()), &state),
            PathBuf::from("/srv/wordperch/plugins")
        );
    }
}
