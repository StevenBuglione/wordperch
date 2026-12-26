#![recursion_limit = "256"]

use workspace_hack as _;

mod address;
mod appoint;
mod checkup;
mod commands;
mod doors;
mod listening;
mod password;
mod relay;
mod restored;
mod setup;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use crate::doors::Doors;
use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};
use tokio::sync::watch;
use wordperch_http::api::{ApiConfig, Upkeep};
use wordperch_http::{FrontDoor, Release};
use wordperch_signals::event::{Job, Outcome as Went, Started};
use wordperch_signals::{Label, Name, Trace};
use wordperch_store::replace::{self, Outcome, Restoration};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const VERSION: &str = include_str!("../../../VERSION");

mod release {
    include!(concat!(env!("OUT_DIR"), "/release.rs"));
}

#[derive(Parser)]
#[command(name = "wordperch", version = VERSION.trim(), about, disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Plugins {
        #[command(subcommand)]
        action: Plugins,
    },
    #[command(external_subcommand)]
    Line(Vec<OsString>),
}

#[derive(Subcommand)]
enum Plugins {
    Install {
        file: PathBuf,
        #[arg(long, value_delimiter = ',')]
        grant: Vec<String>,
    },
    Shelf,
}

const KEY_FILE: &str = "library.tink";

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

fn local_port(var: &impl Fn(&str) -> Option<String>, port: u16) -> anyhow::Result<u16> {
    var("WORDPERCH_LOCAL_PORT")
        .map_or(Ok(port), |p| p.parse())
        .context("WORDPERCH_LOCAL_PORT")
}

fn public_origin() -> String {
    let own = own_address();
    if own.is_empty() {
        address::kept_origin().unwrap_or_default()
    } else {
        own
    }
}

fn own_address() -> String {
    let own = std::env::var("WORDPERCH_PUBLIC_ORIGIN").unwrap_or_default();
    let own = own.trim();
    own.strip_suffix('/').unwrap_or(own).to_owned()
}

fn origins(local: u16, public: &str) -> Vec<String> {
    let mut origins = vec![format!("http://127.0.0.1:{local}"), format!("http://localhost:{local}")];
    if !public.is_empty() {
        origins.push(public.to_owned());
    }
    origins
}

fn reader_address(origins: &[String], base: &str) -> String {
    let origin = origins.last().map_or_default(String::as_str);
    format!("{origin}{base}/reader/")
}

pub(crate) fn own_reader_address() -> anyhow::Result<String> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let origins = origins(local_port(&var, port(&var)?)?, &public_origin());
    Ok(reader_address(
        &origins,
        &var("WORDPERCH_BASE_PATH").unwrap_or_default(),
    ))
}

fn api_config(var: &impl Fn(&str) -> Option<String>, port: u16) -> anyhow::Result<ApiConfig> {
    let state = std::path::absolute(var("WORDPERCH_STATE_DIR").unwrap_or_else(|| "data/state".into()))?;
    let assets = std::path::absolute(var("WORDPERCH_ASSETS_DIR").unwrap_or_else(|| "data/assets".into()))?;
    let local = local_port(var, port)?;
    let public = public_origin();
    let public = public.as_str();
    let origins = origins(local, public);
    let raw = |name: &str| std::env::var(name).ok();
    let base = raw("WORDPERCH_BASE_PATH").unwrap_or_default();
    let identity = wordperch_accounts::identity::Environment::read(&raw, &origins, public, &base, local)
        .map_err(anyhow::Error::msg)
        .context("the identity provider's settings")?;
    let plugins = plugins_folder(var("WORDPERCH_PLUGINS_DIR"), &state);
    let key_file = var("WORDPERCH_KEY_FILE").map_or_else(|| state.join(KEY_FILE), PathBuf::from);
    let backups = match var("WORDPERCH_BACKUP_DIR") {
        Some(dir) => std::path::absolute(dir)?,
        None => state.join("backups"),
    };
    let shared = match var("WORDPERCH_SHARED_DIR").or_else(|| var("WORDPERCH_MUSIC_DIR")) {
        Some(dir) => std::path::absolute(dir)?,
        None => state.join("music-files"),
    };
    Ok(ApiConfig {
        shared,
        address: address::folder().map(|folder| wordperch_address_api::Place {
            folder,
            key_file: key_file.clone(),
            own_address: Some(own_address()).filter(|own| !own.is_empty()),
        }),
        updates: var("WORDPERCH_UPDATES_DIR")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute()),
        state,
        assets,
        backups,
        origins,
        identity,
        key_file: Some(key_file),
        kavita_url: var("WORDPERCH_KAVITA_URL").filter(|v| !v.trim().is_empty()),
        kavita_ca: var("WORDPERCH_KAVITA_CA_FILE")
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from),
        catalog_page_size: var("WORDPERCH_CATALOG_PAGE_SIZE")
            .and_then(|v| v.parse::<i32>().ok())
            .map_or(30, |n| n.clamp(1, 100).unsigned_abs()),
        boot: random_hex(16)?,
        push: wordperch_http::PushOptions::read(&raw, public).map_err(anyhow::Error::msg)?,
        push_round: wordperch_notify::sender::round_every(&raw).map_err(anyhow::Error::msg)?,
        automation: wordperch_http::AutomationOptions::read(&raw),
        intelligence: wordperch_http::api::Intelligence {
            ai_providers: var("WORDPERCH_AI_PROVIDERS").is_some_and(|v| v.split(',').any(|p| !p.trim().is_empty())),
            comparisons: var("WORDPERCH_MODEL_COMPARISON").as_deref() == Some("true"),
        },
        ai: wordperch_http::AiOptions::read(&raw),
        plugins: wordperch_http::api::Plugins {
            folder: plugins,
            shelf: wordperch_plugins::shelf::source(&raw),
        },
        upkeep: Upkeep::read(&raw, VERSION.trim()),
        development_mode: var("WORDPERCH_DEVELOPMENT_MODE").as_deref() == Some("true"),
    })
}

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
            other @ (Component::Prefix(_) | Component::RootDir | Component::Normal(_)) => out.push(other),
        }
    }
    out
}

fn main() -> anyhow::Result<ExitCode> {
    drop(wordperch_net::provider().install_default());
    let cli = Cli::parse();
    wordperch_signals::log::start(
        tracing_subscriber::EnvFilter::try_from_env("WORDPERCH_LOG").unwrap_or_else(|_| "info".into()),
    );
    match cli.command {
        Some(Command::Line(args)) => Ok(commands::run(commands::Line::parse(&args))),
        Some(Command::Plugins {
            action: Plugins::Install { file, grant },
        }) => install_plugin(&file, &grant),
        Some(Command::Plugins { action: Plugins::Shelf }) => check_shelf(),
        None => run(),
    }
}

enum Ended {
    Stopped,
    Restarting,
}

fn run() -> anyhow::Result<ExitCode> {
    let state = wordperch_store::Folders::from_env()?.state;
    let Some(_alone) = wordperch_store::Alone::on(&state).context("the data folder can't be locked")? else {
        return Ok(commands::refused(&format!(
            "another WordPerch server already runs on {}. Stop that one first.",
            state.display()
        )));
    };
    let mut stopping = None;
    loop {
        let started = Instant::now();
        let settings = Settings::from_env()?;
        if let Err(problem) = migrate_store() {
            return Ok(commands::refused(&problem));
        }
        wordperch_http::require_reader_client(&settings.web, voice_trial()).map_err(anyhow::Error::msg)?;
        let stop = match &stopping {
            Some(stop) => watch::Receiver::clone(stop),
            None => stopping.insert(watch_signals()?).clone(),
        };
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
        let ended = runtime.block_on(serve(settings, stop, started));
        runtime.shutdown_timeout(Duration::from_secs(10));
        match ended? {
            Ended::Stopped => return Ok(ExitCode::SUCCESS),
            Ended::Restarting => tracing::info!("starting again"),
        }
    }
}

fn watch_signals() -> anyhow::Result<watch::Receiver<bool>> {
    let (stop, stopping) = watch::channel(false);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    std::thread::Builder::new().name("signals".to_owned()).spawn(move || {
        runtime.block_on(shutdown_signal());
        stop.send_replace(true);
    })?;
    Ok(stopping)
}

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

fn migrate_store() -> Result<(), String> {
    let folders = wordperch_store::Folders::from_env().map_err(|error| error.to_string())?;
    let start = || open_store(&folders);
    let (outcome, migrated) = Restoration::new(&folders.state, &folders.assets).open(&start)?;
    tell_restore(outcome, &folders.state);
    let version = migrated
        .version
        .as_ref()
        .map_or("none", wordperch_store::SchemaVersion::as_str);
    if migrated.restored {
        tracing::warn!("put back the database from before an interrupted upgrade");
    }
    tracing::info!(version, applied = migrated.applied, "the database is at its schema");
    Ok(())
}

fn tell_restore(outcome: Outcome, state: &std::path::Path) {
    match outcome {
        Outcome::Nothing => {}
        Outcome::Restored => {
            tracing::info!("the server now runs with the restored backup");
            let var = |name: &str| std::env::var(name).ok();
            restored::note_in_the_log(state, &plugins_folder(var("WORDPERCH_PLUGINS_DIR"), state));
            let effects = replace::status(state).and_then(|found| found.effects);
            if effects.is_some_and(|effects| !effects.access_kept) {
                tracing::warn!("what was revoked since that backup could not be read, so some access may be back");
            }
        }
        Outcome::Failed(why) => Trace::fresh().within(|| {
            tracing::warn!(why, "the backup was not restored; the server keeps what it had");
            let told = replace::status(state).and_then(|found| found.reason);
            let interrupted = told.as_deref() == Some(replace::INTERRUPTED);
            wordperch_signals::send(Job {
                job: Label::new("restore"),
                outcome: Went::from_ok(false),
                reason: Some(Label::new(if interrupted {
                    replace::INTERRUPTED
                } else {
                    replace::NOT_STARTED
                })),
                took: Duration::ZERO,
            });
        }),
    }
}

fn open_store(folders: &wordperch_store::Folders) -> Result<wordperch_store::Migrated, String> {
    let said = |error: &dyn std::fmt::Display| error.to_string();
    let migrated = wordperch_store::migrate(&folders.state, &folders.assets).map_err(|error| said(&error))?;
    let store = wordperch_store::Store::open(folders.state.join(wordperch_store::DATABASE_FILE))
        .map_err(|error| said(&error))?;
    store
        .read(|db| wordperch_accounts::owner::name(db).map(drop))
        .map_err(|error| said(&error))?;
    Ok(migrated)
}

fn check_shelf() -> anyhow::Result<ExitCode> {
    let count = restored::shelf()
        .complete()
        .map_err(|why| anyhow::anyhow!("the plugins that ship with WordPerch aren't all here: {why}"))?;
    writeln!(std::io::stdout(), "{count} plugins")?;
    Ok(ExitCode::SUCCESS)
}

fn install_plugin(file: &std::path::Path, grants: &[String]) -> anyhow::Result<ExitCode> {
    let bytes = std::fs::read(file).with_context(|| format!("could not read {}", file.display()))?;
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let api = api_config(&var, port(&var)?)?;
    if let Err(problem) = migrate_store() {
        return Ok(commands::refused(&problem));
    }
    let installed = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(wordperch_http::api::install_plugin::<wordperch_server::Wired>(
            &api, bytes, grants,
        ))
        .map_err(anyhow::Error::msg)?;
    writeln!(std::io::stdout(), "{installed}")?;
    Ok(ExitCode::SUCCESS)
}

fn running_release() -> Release {
    let build = std::env::var("WORDPERCH_BUILD")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(release::BUILD);
    let release = Release {
        version: VERSION.trim().to_owned(),
        build,
        changelog: release::CHANGELOG.map(str::to_owned),
        local_build: std::env::var("WORDPERCH_LOCAL_BUILD").as_deref() == Ok("1"),
    };
    if release.local_build {
        tracing::warn!(
            build,
            "this server runs a local build: nobody signed the bundle it came from"
        );
    }
    release
}

async fn serve(settings: Settings, mut stop: watch::Receiver<bool>, started: Instant) -> anyhow::Result<Ended> {
    let restart = settings.api.upkeep.restart.clone();
    let closing = settings.api.upkeep.closing.clone();
    wordperch_http::api::permissions_ready::<wordperch_server::Wired>().map_err(anyhow::Error::msg)?;
    let startup = wordperch_http::api::Startup::before_serving::<wordperch_server::Wired>(&settings.api);
    let listener = listening::listen(settings.bind)
        .await
        .with_context(|| format!("could not listen on {}", settings.bind))?;
    let release = running_release();
    let rehearsal = settings.api.upkeep.rehearsal;
    let reader = reader_address(&settings.api.origins, &settings.base);
    let (app, closer) = wordperch_http::serving::<wordperch_server::Wired>(FrontDoor {
        base: settings.base,
        web: settings.web,
        release,
        api: settings.api,
        startup,
    });
    tracing::info!(address = %settings.bind, "WordPerch is listening");
    wordperch_signals::send(Started {
        version: Name::of(VERSION.trim()),
        took: started.elapsed(),
    });
    if !rehearsal {
        let managed = std::env::var("WORDPERCH_MANAGED").as_deref() == Ok("1");
        commands::greet_first_owner(&reader, managed);
    }
    let doors = Doors::open(listener, app, rehearsal);
    let ended = tokio::select! {
        _ = stop.wait_for(|stop| *stop) => Ended::Stopped,
        () = restart.asked() => Ended::Restarting,
    };
    tracing::info!("stopping");
    closing.begin();
    doors.close().await;
    closer.close().await;
    Ok(ended)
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

    #[test]
    fn command_lines_reach_the_exact_matching() {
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
    fn the_key_stays_where_the_person_put_it() {
        let set = |name: &str| match name {
            "WORDPERCH_STATE_DIR" => Some("/srv/state".to_owned()),
            "WORDPERCH_KEY_FILE" => Some("/srv/secrets/mine.tink".to_owned()),
            _ => None,
        };
        let file = |config: ApiConfig| config.key_file.unwrap();
        assert_eq!(
            file(api_config(&set, 8785).unwrap()),
            PathBuf::from("/srv/secrets/mine.tink")
        );
        let unset = |name: &str| set(name).filter(|_| name != "WORDPERCH_KEY_FILE");
        assert_eq!(
            file(api_config(&unset, 8785).unwrap()),
            PathBuf::from("/srv/state/library.tink")
        );
    }

    #[test]
    fn the_plugins_folder_is_absolute_and_normalised() {
        let state = std::path::absolute("state").unwrap();
        assert_eq!(plugins_folder(None, &state), state.join("plugins"));
        assert_eq!(
            plugins_folder(Some("/srv/wordperch/./x/../plugins".into()), &state),
            PathBuf::from("/srv/wordperch/plugins")
        );
    }
}
