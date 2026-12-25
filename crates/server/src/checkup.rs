use std::path::PathBuf;
use std::sync::Arc;

use wordperch_agents::discovery::EngineStatus;
use wordperch_agents::host::Env;
use wordperch_agents::service::Engines;
use wordperch_jobs_api::Queue as _;
use wordperch_jobs_api::backup::{Ended, KIND, NIGHTLY_SUBJECT, Origin, Plan, SUBJECT};
use wordperch_manager_api::{Before, Check, Code, Entry, Finding, Logs, More, Problem};
use wordperch_store::{Folders, Store};
use wordperch_telemetry::Kept;
use wordperch_telemetry_api::{Problem as Recorded, Records as _};

use crate::Settings;

const MOST_ENTRIES: u32 = 50;

pub(crate) fn check() -> Result<Option<String>, String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let mut found = match Settings::from_env() {
        Ok(settings) => {
            let reader = crate::reader_address(&settings.api.origins, &settings.base);
            let mut found = runtime.block_on(wordperch_http::api::checkup::<wordperch_server::Wired>(
                &settings.api,
                &reader,
            ));
            found.push(Finding::good(Check::Settings, "Every setting can be used."));
            found
        }
        Err(error) => vec![Finding::broken(Check::Settings, refused(&error))],
    };
    found.push(runtime.block_on(sandbox()));
    serde_json::to_string(&found)
        .map(Some)
        .map_err(|error| error.to_string())
}

fn refused(error: &anyhow::Error) -> Problem {
    let said = format!("{error:#}");
    let name = said
        .split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .find(|word| word.starts_with("WORDPERCH_"));
    let message = name.map_or_else(
        || "The settings for the sign-in service can't be used.".to_owned(),
        |name| format!("The value of {name} can't be used."),
    );
    Problem::new(Code::SettingRefused, message)
}

async fn sandbox() -> Finding {
    let env: Env = Arc::new(|name: &str| std::env::var(name).ok());
    let engines = Engines::system(&env, &format!("doctor {}", std::process::id())).await;
    let status = engines.detect().await;
    engines.stop().await;
    match status {
        EngineStatus::Ready { .. } => Finding::good(Check::Sandbox, "The AI programs can run."),
        EngineStatus::Unavailable(why) => Finding::notice(
            Check::Sandbox,
            Problem::new(Code::SandboxNotReady, format!("The AI programs can't run yet. {why}.")),
        ),
    }
}

pub(crate) fn records() -> Result<Option<Kept>, String> {
    let folders = Folders::from_env().map_err(|error| error.to_string())?;
    if !folders.state.join(wordperch_telemetry_api::FILE).exists() {
        return Ok(None);
    }
    Kept::open(&folders.state, crate::VERSION.trim())
        .map(Some)
        .map_err(|error| error.to_string())
}

fn entry(found: Recorded, more: Option<More>) -> Entry {
    Entry {
        number: found.id,
        message: found.text,
        severity: found.severity,
        times: found.count,
        first: found.first,
        last: found.last,
        from_device: found.device.is_some(),
        more,
    }
}

pub(crate) fn problems(number: Option<i64>) -> Result<Option<String>, String> {
    let failed = |error: &dyn std::fmt::Display| error.to_string();
    let entries = match (records()?, number) {
        (None, _) => Vec::new(),
        (Some(records), None) => records
            .problems(None, MOST_ENTRIES)
            .map_err(|error| failed(&error))?
            .into_iter()
            .map(|found| entry(found, None))
            .collect(),
        (Some(records), Some(number)) => records
            .problem(number)
            .map_err(|error| failed(&error))?
            .map(|detail| {
                let more = More {
                    names: detail.codes.into_iter().map(|(name, _)| name).collect(),
                    places: detail.places,
                    app: detail.app,
                    system: detail.system,
                    server: detail.server,
                    before: detail
                        .before
                        .into_iter()
                        .map(|step| Before {
                            at: step.at,
                            message: step.text,
                            name: step.code,
                        })
                        .collect(),
                };
                entry(detail.problem, Some(more))
            })
            .into_iter()
            .collect(),
    };
    serde_json::to_string(&Logs { entries })
        .map(Some)
        .map_err(|error| error.to_string())
}

fn backups_folder(folders: &Folders) -> std::io::Result<PathBuf> {
    match std::env::var_os("WORDPERCH_BACKUP_DIR").filter(|folder| !folder.is_empty()) {
        Some(folder) => std::path::absolute(folder),
        None => Ok(folders.state.join("backups")),
    }
}

pub(crate) fn back_up_now() -> Result<Option<String>, String> {
    use wordperch_jobs_api::Backup as _;
    let (store, folders) = crate::commands::store()?;
    if is_backing_up(&store)? {
        return Err("the server is making a backup already; look again in a few minutes".to_owned());
    }
    let directory = backups_folder(&folders).map_err(|error| error.to_string())?;
    let plan = Plan {
        directory: &directory,
        assets: &folders.assets,
        origin: Origin::Manual,
        keep: None,
    };
    match wordperch_jobs::Jobs::run(&store, plan, &mut |_, _| true) {
        Ok(manifest) => Ok(Some(manifest.to_line())),
        Err(Ended::Failed("backup_no_space")) => Err("there isn't enough free space for a backup".to_owned()),
        Err(Ended::Failed(_) | Ended::Superseded) => {
            Err(format!("the backup couldn't be written to {}", directory.display()))
        }
    }
}

fn is_backing_up(store: &Store) -> Result<bool, String> {
    for subject in [SUBJECT, NIGHTLY_SUBJECT] {
        let state = store
            .read(|db| Ok::<_, wordperch_store::Error>(wordperch_jobs::Jobs::open_state(db, KIND, subject)?))
            .map_err(|error| error.to_string())?;
        if state.as_deref() == Some("running") {
            return Ok(true);
        }
    }
    Ok(false)
}
