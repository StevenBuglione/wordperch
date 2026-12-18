//! The `wordperch` binary: command line, configuration from the `WORDPERCH_*` environment, wiring and,
//! until the switchover, the supervised Kotlin child.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

mod commands;
mod kotlin;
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
use wordperch_http::{FrontDoor, Release, Upstream};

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
    /// The WebAssembly plugins the front door runs (M9).
    Plugins {
        #[command(subcommand)]
        action: Plugins,
    },
    /// The Kotlin server's command lines (`commands.rs`): `admin ...`, `backup ...`, `agents check` and `relay` run
    /// here (M10), `backup export-since|import-writes` still on the Kotlin server, and any other command line is
    /// answered with Kotlin's usage.
    #[command(external_subcommand)]
    Kotlin(Vec<OsString>),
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

/// The server's settings, which the Kotlin server reads too, with its defaults. Commands read none of them.
struct Settings {
    bind: SocketAddr,
    base: String,
    web: PathBuf,
    /// The account routes, or `None` when `WORDPERCH_RUST_ROUTES=off` passes them all to Kotlin.
    api: Option<ApiConfig>,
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
            api: routes(&var, port)?,
        })
    }
}

/// `WORDPERCH_KOTLIN_SERVER`, which only serving needs.
fn kotlin_program() -> anyhow::Result<PathBuf> {
    std::env::var_os("WORDPERCH_KOTLIN_SERVER")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .context("set WORDPERCH_KOTLIN_SERVER to the Kotlin server's bin/wordperch")
}

fn port(var: &impl Fn(&str) -> Option<String>) -> anyhow::Result<u16> {
    var("WORDPERCH_PORT")
        .as_deref()
        .unwrap_or("8785")
        .parse()
        .context("WORDPERCH_PORT")
}

/// The account routes' settings, or `None` when `WORDPERCH_RUST_ROUTES=off` passes them all to Kotlin.
fn routes(var: &impl Fn(&str) -> Option<String>, port: u16) -> anyhow::Result<Option<ApiConfig>> {
    match var("WORDPERCH_RUST_ROUTES").as_deref() {
        Some("off") => Ok(None),
        None | Some("on") => api_config(var, port).map(Some),
        Some(_) => bail!("WORDPERCH_RUST_ROUTES must be on or off"),
    }
}

/// The account routes' settings, read as Kotlin reads the same variables.
fn api_config(var: &impl Fn(&str) -> Option<String>, port: u16) -> anyhow::Result<ApiConfig> {
    let state = std::path::absolute(var("WORDPERCH_STATE_DIR").unwrap_or_else(|| "data/state".into()))?;
    let assets = std::path::absolute(var("WORDPERCH_ASSETS_DIR").unwrap_or_else(|| "data/assets".into()))?;
    // The Kotlin child is given the public port as its local port unless one is set (see kotlin.rs).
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
        catalog_syncs: !std::env::var("WORDPERCH_KOTLIN_OFF")
            .unwrap_or_default()
            .split(',')
            .any(|n| n.trim() == "catalog-sync"),
        catalog_page_size: var("WORDPERCH_CATALOG_PAGE_SIZE")
            .and_then(|v| v.parse::<i32>().ok())
            .map_or(30, |n| n.clamp(1, 100).unsigned_abs()),
        local_model: std::env::var("WORDPERCH_LOCAL_OLLAMA_MODEL").is_ok_and(|m| !m.trim().is_empty()),
        // Set once the front door makes this start's boot ID (see `serve`).
        boot: String::new(),
        push: wordperch_http::PushOptions::read(&raw, public).map_err(anyhow::Error::msg)?,
        push_round: wordperch_http::push_round_every(&raw).map_err(anyhow::Error::msg)?,
        automation: wordperch_http::AutomationOptions::read(&raw),
        intelligence: wordperch_http::api::Intelligence {
            // On by default since S9; `off` is the rollback.
            rust: match var("WORDPERCH_RUST_INTELLIGENCE").as_deref() {
                Some("off") => false,
                None | Some("on") => true,
                Some(_) => bail!("WORDPERCH_RUST_INTELLIGENCE must be on or off"),
            },
            ai_providers: var("WORDPERCH_AI_PROVIDERS").is_some_and(|v| v.split(',').any(|p| !p.trim().is_empty())),
            comparisons: var("WORDPERCH_MODEL_COMPARISON").as_deref() == Some("true"),
        },
        ai: wordperch_http::AiOptions::read(&raw),
        plugins: wordperch_http::api::Plugins {
            // On by default since the plugin cut-over (M9 slice 10); `off` is the rollback.
            rust: match var("WORDPERCH_RUST_PLUGINS").as_deref() {
                None | Some("on") => true,
                Some("off") => false,
                Some(_) => bail!("WORDPERCH_RUST_PLUGINS must be on or off"),
            },
            folder: plugins,
        },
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

/// `WORDPERCH_KOTLIN_OFF` for the Kotlin child: what the environment already switches off, plus the runners Rust runs
/// instead while it answers its routes: providers' sessions, catalogue syncs (queueing and running them, every
/// library's: `catalog-sync`), recording the covers readers open on the sign-in wall (N5-1: the front door records every
/// cover either server serves), preparing books and drawing their pages, backup jobs, the whole job queue with its
/// start-up recovery (`jobs`, M10 slice 4), the push round, automations' sends to webhooks, Readwise and Markdown
/// folders (Kotlin's round then sends only to plugin hooks), and the hourly Home edition (`home-editions`, M10 slice
/// S5a). While Rust runs Intelligence (`intelligence`), every model and agent run, the start-up AI task sweep and
/// device-code refreshes are Rust's too. While it runs plugins (`plugins`), the
/// plugin host and the whole automation round are (`plugins`, `automations`): only one host may run a plugin, and only
/// one round may send to its hooks.
fn kotlin_off(set: &str, rust_routes: bool, intelligence: bool, plugins: bool) -> Option<String> {
    let mut names: Vec<&str> = set.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
    for runner in [
        "provider-sessions",
        "catalog-sync-runs",
        "sign-in-wall",
        "originals",
        "pdf-pages-runs",
        "backup-runs",
        "push",
        "automation-sends",
        "catalog-sync",
        "jobs",
        "home-editions",
    ] {
        if rust_routes && !names.contains(&runner) {
            names.push(runner);
        }
    }
    for runner in ["ai-sweep", "device-code", "intelligence-runs"] {
        if intelligence && !names.contains(&runner) {
            names.push(runner);
        }
    }
    for runner in ["automations", "plugins"] {
        if rust_routes && plugins && !names.contains(&runner) {
            names.push(runner);
        }
    }
    (!names.is_empty()).then(|| names.join(","))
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
        // Commands read no server setting (M10 slice S2a): only those the Kotlin server still runs need its path.
        Some(Command::Kotlin(args)) => {
            commands::run(commands::Line::parse(&args));
            Err(kotlin::exec_command(&kotlin_program()?, &args))
        }
        Some(Command::Plugins {
            action: Plugins::Install { file, grant },
        }) => install_plugin(&file, &grant),
        None => {
            let kotlin = kotlin_program()?;
            let settings = Settings::from_env()?;
            migrate_store();
            // Kotlin's `requireReaderClient`, before anything starts.
            wordperch_http::require_reader_client(&settings.web, voice_trial()).map_err(anyhow::Error::msg)?;
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(serve(settings, kotlin))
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
/// the database, writing Flyway's history as Flyway would, and makes the installation row. Kotlin's Flyway in the
/// child then finds nothing to apply and validates that history. A database it must refuse ends the command as Kotlin
/// ended it: the reason and exit code 1, before anything listens or the child starts.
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
/// server stopped. It reads only the account routes' settings, and migrates the database first, whatever the switches
/// say. Nothing is installed where the front door doesn't run plugins: that rollback goes with the switches (D7).
#[expect(
    clippy::print_stdout,
    reason = "the command's answer, for the release command to show"
)]
fn install_plugin(file: &std::path::Path, grants: &[String]) -> anyhow::Result<()> {
    let bytes = std::fs::read(file).with_context(|| format!("could not read {}", file.display()))?;
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let api = routes(&var, port(&var)?)?;
    migrate_store();
    let Some(api) = api else {
        println!("WORDPERCH_RUST_ROUTES=off leaves plugins to Kotlin: nothing installed");
        return Ok(());
    };
    let installed = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(wordperch_http::api::install_plugin(&api, bytes, grants))
        .map_err(anyhow::Error::msg)?;
    println!(
        "{}",
        installed
            .as_deref()
            .unwrap_or("WORDPERCH_RUST_PLUGINS=off leaves plugins to Kotlin: nothing installed")
    );
    Ok(())
}

/// This start's boot ID, given to the Kotlin child and to Rust's routes alike (S10): 32 hex digits, which Kotlin's
/// `BootId` accepts as they are.
fn share_boot(api: &mut Option<ApiConfig>) -> anyhow::Result<String> {
    let boot = random_hex(16)?;
    if let Some(api) = api {
        api.boot.clone_from(&boot);
    }
    Ok(boot)
}

async fn serve(mut settings: Settings, kotlin: PathBuf) -> anyhow::Result<()> {
    let boot_id = share_boot(&mut settings.api)?;
    // Running Intelligence, the front door sweeps the AI tasks and containers the last start left, and starts its
    // agent host, before Kotlin starts, which then runs no model or agent (`intelligence-runs`, #268).
    let intelligence = settings.api.as_ref().is_some_and(ApiConfig::runs_intelligence);
    let plugins = settings.api.as_ref().is_some_and(ApiConfig::runs_plugins);
    let startup = match &settings.api {
        Some(api) => wordperch_http::api::Startup::before_kotlin(api).await,
        None => wordperch_http::api::Startup::default(),
    };
    let listener = tokio::net::TcpListener::bind(settings.bind)
        .await
        .with_context(|| format!("could not listen on {}", settings.bind))?;
    // Kotlin's calls to Rust (`/internal/prepare`) arrive on a loopback port of their own.
    let internal = match settings.api {
        Some(_) => Some(std::net::TcpListener::bind(("127.0.0.1", 0)).context("could not listen on loopback")?),
        None => None,
    };
    let front_door = internal
        .as_ref()
        .map(|l| l.local_addr().map(|a| format!("http://{a}")))
        .transpose()?;
    let child = kotlin::Kotlin {
        program: kotlin,
        port: free_port()?,
        front_door,
        public_port: settings.bind.port(),
        boot_id,
        secret: random_hex(32)?,
        off: kotlin_off(
            &std::env::var("WORDPERCH_KOTLIN_OFF").unwrap_or_default(),
            settings.api.is_some(),
            intelligence,
            plugins,
        ),
    };
    let (ready_tx, ready) = watch::channel(false);
    let (stop_tx, stop) = watch::channel(false);
    let port = child.port;
    let upstream = Upstream::new(port, ready).with_internal_secret(&child.secret);
    let supervisor = tokio::spawn(child.supervise(ready_tx, stop));
    let release = Release {
        version: VERSION.trim().to_owned(),
        build: release::BUILD,
        changelog: release::CHANGELOG.map(str::to_owned),
    };
    let (app, closer) = wordperch_http::serving(FrontDoor {
        base: settings.base,
        web: settings.web,
        release,
        upstream,
        api: settings.api,
        internal,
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
    // Plugins stop before Kotlin, which they may still be reading the database beside.
    closer.close().await;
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
                matches!(cli.command, Some(Command::Kotlin(ref args)) if args.len() == line.len()),
                "{line:?}"
            );
        }
    }

    /// The ID Rust's routes check reading leases against is the one the Kotlin child is given, and Kotlin's
    /// `BootId` takes it as it is (16 to 128 of `A-Za-z0-9_-`) rather than making its own.
    #[test]
    fn both_servers_share_one_boot_id() {
        let mut api = Some(ApiConfig {
            state: PathBuf::from("state"),
            assets: PathBuf::from("assets"),
            backups: PathBuf::from("state/backups"),
            origins: Vec::new(),
            identity: wordperch_accounts::identity::Environment::read(&|_| None, &[], "", "", 8785).unwrap(),
            key_file: None,
            kavita_url: None,
            kavita_ca: None,
            admit_readers: false,
            catalog_syncs: true,
            catalog_page_size: 30,
            local_model: false,
            boot: String::new(),
            push: wordperch_http::PushOptions::read(&|_| None, "").unwrap(),
            push_round: std::time::Duration::from_secs(60),
            automation: wordperch_http::AutomationOptions::read(&|_| None),
            intelligence: wordperch_http::api::Intelligence::default(),
            ai: wordperch_http::AiOptions::default(),
            plugins: wordperch_http::api::Plugins::default(),
        });
        let boot = share_boot(&mut api).unwrap();
        assert_eq!(api.unwrap().boot, boot);
        assert!((16..=128).contains(&boot.len()));
        assert!(
            boot.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        );
        assert_ne!(share_boot(&mut None).unwrap(), boot, "every start has its own");
    }

    /// Running Intelligence, the Kotlin child runs no model or agent, sweeps no AI task and refreshes no device code;
    /// without it, or with every route Kotlin's, it keeps them. Names already set are kept once.
    #[test]
    fn kotlin_runs_no_intelligence_while_rust_does() {
        let routes = "provider-sessions,catalog-sync-runs,sign-in-wall,originals,pdf-pages-runs,backup-runs,push,\
                      automation-sends,catalog-sync,jobs,home-editions";
        assert_eq!(kotlin_off("", true, false, false).as_deref(), Some(routes));
        assert_eq!(
            kotlin_off("", true, true, false),
            Some(format!("{routes},ai-sweep,device-code,intelligence-runs"))
        );
        assert_eq!(
            kotlin_off("jobs, intelligence-runs", true, true, false).as_deref(),
            Some(
                "jobs,intelligence-runs,provider-sessions,catalog-sync-runs,sign-in-wall,originals,pdf-pages-runs,\
                 backup-runs,push,automation-sends,catalog-sync,home-editions,ai-sweep,device-code"
            )
        );
        assert_eq!(kotlin_off("", false, false, false), None);
        assert_eq!(kotlin_off("jobs", false, false, false).as_deref(), Some("jobs"));
    }

    /// Running plugins, the Kotlin child builds no plugin host and runs no automation round (D6: `automation-sends`
    /// stays beside `automations`); with every route Kotlin's, it keeps both.
    #[test]
    fn kotlin_runs_no_plugin_while_rust_does() {
        let routes = "provider-sessions,catalog-sync-runs,sign-in-wall,originals,pdf-pages-runs,backup-runs,push,\
                      automation-sends,catalog-sync,jobs,home-editions";
        assert_eq!(
            kotlin_off("", true, false, true),
            Some(format!("{routes},automations,plugins"))
        );
        assert_eq!(
            kotlin_off("automations", true, false, true),
            Some(format!("automations,{routes},plugins"))
        );
        assert_eq!(kotlin_off("", false, false, true), None);
    }

    /// The front door runs plugins unless `WORDPERCH_RUST_PLUGINS=off`, the rollback (M9 slice 10).
    #[test]
    fn plugins_are_rusts_unless_turned_off() {
        let plugins = |value: Option<&str>| {
            let var = |name: &str| {
                (name == "WORDPERCH_RUST_PLUGINS")
                    .then(|| value.map(str::to_owned))
                    .flatten()
            };
            api_config(&var, 8785).map(|config| config.runs_plugins())
        };
        assert!(plugins(None).unwrap());
        assert!(plugins(Some("on")).unwrap());
        assert!(!plugins(Some("off")).unwrap());
        assert!(plugins(Some("yes")).is_err());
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
