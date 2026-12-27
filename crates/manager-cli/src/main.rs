use workspace_hack as _;

mod agent;
mod args;
mod guided;
mod picture;
mod picture_file;
mod skill;
mod tell;
mod words;

use std::ffi::OsString;
use std::io::{self, BufRead as _, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser as _;
use clap::error::ErrorKind;
use wordperch_manager::bundle::{self, Contents, Database};
use wordperch_manager::{Installer, Outside, Place, System, host, releases};
use wordperch_manager_api::{
    Answer, Answered, Bundle, Change, Code, Exit, Install, Manager as _, Problem, Removal, SetupState,
    Source as Origin, Start, Takeover, Trust, Wanted, schema,
};

use crate::args::{Command, Line, Source, Work};
use crate::picture_file::Purpose;
use crate::tell::Teller;

const VERSION: &str = include_str!("../../../VERSION");

fn main() -> ExitCode {
    drop(wordperch_net::provider().install_default());
    let words: Vec<OsString> = std::env::args_os().collect();
    let line = match Line::try_parse_from(&words) {
        Ok(line) => line,
        Err(error) => return unparsed(&words, &error),
    };
    let (json, name) = (line.json, line.command.name());
    match run(line) {
        Ok(Said::Answer(answered)) => finish(json, &Answer::done(name, *answered)),
        Ok(Said::Text(text)) => printed(&writeln!(io::stdout(), "{text}")),
        Ok(Said::Nothing) => ExitCode::SUCCESS,
        Err(problem) => finish(json, &Answer::failed(name, problem)),
    }
}

enum Said {
    Answer(Box<Answered>),
    Text(String),
    Nothing,
}

fn printed(written: &io::Result<()>) -> ExitCode {
    if written.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn unparsed(words: &[OsString], error: &clap::Error) -> ExitCode {
    if matches!(error.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
        return printed(&error.print());
    }
    if !words.iter().any(|word| word == "--json") {
        drop(error.print());
        return ExitCode::from(Code::BadArguments.exit().status());
    }
    let text = error.render().to_string();
    let first = text.lines().next().unwrap_or_default();
    let message = first.strip_prefix("error: ").unwrap_or(first).to_owned();
    finish(
        true,
        &Answer::failed("arguments", Problem::new(Code::BadArguments, message)),
    )
}

fn status(answer: &Answer) -> u8 {
    match (&answer.problem, &answer.result) {
        (Some(problem), _) => problem.code.exit().status(),
        (None, Some(Answered::Checkup(found))) if !found.healthy => Exit::NeedsAttention.status(),
        (None, Some(Answered::Setup(state))) if !state.finished && state.is_real() => Exit::NeedsAttention.status(),
        (None, _) => 0,
    }
}

fn finish(json: bool, answer: &Answer) -> ExitCode {
    let status = status(answer);
    let written = if json {
        serde_json::to_string(answer)
            .map_err(io::Error::from)
            .and_then(|text| writeln!(io::stdout(), "{text}"))
    } else if let Some(problem) = &answer.problem {
        words::problem(&mut io::stderr(), problem)
    } else if let Some(answered) = &answer.result {
        words::answer(&mut io::stdout(), answered)
    } else {
        Ok(())
    };
    match written {
        Err(_) if status == 0 => ExitCode::FAILURE,
        _ => ExitCode::from(status),
    }
}

fn run(line: Line) -> Result<Said, Problem> {
    let teller = Teller::new(line.json);
    let manager = || installer(line.folder.as_deref());
    let changed = |change| Said::Answer(Box::new(Answered::Change(change)));
    Ok(match line.command {
        Command::Schema => Said::Text(format!("{:#}", schema())),
        Command::Bundle { work } => {
            build(&work)
                .map_err(|error| Problem::new(Code::Failed, format!("The bundle couldn't be made: {error}.")))?;
            Said::Nothing
        }
        Command::Setup(given) => {
            let request = guided::request(*given, teller.is_watched())?;
            set_up(manager()?.setup(&request, &teller)?, &teller)
        }
        Command::Agent { work } => Said::Answer(Box::new(agent::run(work, &teller)?)),
        Command::Skill => Said::Text(skill::text()),
        Command::Status => Said::Answer(Box::new(Answered::Status(manager()?.status()?))),
        Command::Connect => Said::Answer(Box::new(Answered::Connection(manager()?.connect()?))),
        Command::Install {
            source,
            port,
            key,
            no_start,
        } => changed(install(&manager()?, source, (port, key, !no_start), &teller)?),
        Command::Update { source } => changed(update(&manager()?, source, &teller)?),
        Command::Rollback { plan } => changed(manager()?.rollback(plan.dry_run, &teller)?),
        Command::Takeover {
            from: Some(folder),
            file: Some(file),
            unsigned,
            plan,
            ..
        } => changed(manager()?.take_over(&takeover(&folder, file, unsigned, plan.dry_run)?, &teller)?),
        Command::Takeover { plan, .. } => changed(manager()?.give_back(plan.dry_run, &teller)?),
        Command::Updates {
            from,
            releases,
            by_hand,
        } => {
            let chosen = origin(from, releases, by_hand)?;
            Said::Answer(Box::new(Answered::Updates(manager()?.updates(chosen.as_ref())?)))
        }
        Command::Doctor { fix } => Said::Answer(Box::new(Answered::Checkup(manager()?.doctor(fix)?))),
        Command::Logs { number } => Said::Answer(Box::new(Answered::Logs(manager()?.logs(number)?))),
        Command::Start { port, plan } => changed(manager()?.start(Start {
            port,
            dry_run: plan.dry_run,
        })?),
        Command::Stop { plan } => changed(manager()?.stop(plan.dry_run)?),
        Command::Uninstall {
            delete_data,
            confirm,
            plan,
        } => {
            let removal = Removal {
                delete_data,
                confirmed: confirm,
                dry_run: plan.dry_run,
            };
            changed(uninstall(&manager()?, removal, line.json)?)
        }
        Command::Server { args } | Command::Own(args) => {
            let (run, _lock) = manager()?.server_command(&args)?;
            return Err(not_started(&host::become_server(&run)));
        }
        Command::Serve => match manager()?.serving()? {
            Some(run) => return Err(not_started(&host::become_server(&run))),
            None => Said::Nothing,
        },
        Command::HoldAddress => return Err(not_started(&host::become_server(&manager()?.holding_address()?))),
        Command::RenewServices => quietly(manager()?.renew_services())?,
        Command::AnswerRequest => quietly(manager()?.answer_request())?,
        Command::Resume => quietly(manager()?.resume())?,
    })
}

fn quietly(done: Result<(), Problem>) -> Result<Said, Problem> {
    done.map(|()| Said::Nothing)
}

fn takeover(folder: &Path, file: PathBuf, unsigned: bool, dry_run: bool) -> Result<Takeover, Problem> {
    let folder = std::path::absolute(folder)
        .map_err(|error| Problem::new(Code::BadArguments, format!("{}: {error}", folder.display())))?;
    Ok(Takeover {
        bundle: local(file, unsigned, dry_run),
        folder,
    })
}

fn not_started(error: &io::Error) -> Problem {
    Problem::new(Code::Failed, format!("The server's program didn't start: {error}."))
}

fn set_up(mut state: SetupState, teller: &Teller) -> Said {
    if state.finished && state.is_real() {
        Purpose::Setup.forget();
    }
    state.person = state.person.as_ref().map(|need| teller.with_code(need));
    Said::Answer(Box::new(Answered::Setup(state)))
}

fn origin(from: Option<PathBuf>, releases: Option<String>, by_hand: bool) -> Result<Option<Origin>, Problem> {
    let folder = from
        .map(std::path::absolute)
        .transpose()
        .map_err(|error| Problem::new(Code::SourceRefused, format!("That folder can't be named: {error}.")))?;
    let chosen = folder.map(Origin::Folder).or(releases.map(Origin::Releases));
    Ok(chosen.or(by_hand.then_some(Origin::ByHand)))
}

fn local(file: PathBuf, unsigned: bool, dry_run: bool) -> Bundle {
    let trust = if unsigned { Trust::Unsigned } else { Trust::Signed };
    Bundle { file, trust, dry_run }
}

fn asked(source: Source, key: Option<PathBuf>) -> (Bundle, Option<Wanted>) {
    let wanted = source.file.is_none().then_some(Wanted {
        from: source.releases,
        version: source.version,
        key,
    });
    let file = source.file.unwrap_or_default();
    (local(file, source.unsigned, source.dry_run), wanted)
}

fn install(
    manager: &Installer<System>,
    source: Source,
    (port, key, start): (Option<u16>, Option<PathBuf>, bool),
    teller: &Teller,
) -> Result<Change, Problem> {
    let (bundle, wanted) = asked(source, key.clone());
    let request = Install {
        bundle,
        port,
        key,
        start,
    };
    match wanted {
        Some(wanted) => manager.install_published(&wanted, &request, teller),
        None => manager.install(&request, teller),
    }
}

fn update(manager: &Installer<System>, source: Source, teller: &Teller) -> Result<Change, Problem> {
    let (bundle, wanted) = asked(source, None);
    match wanted {
        Some(wanted) => manager.update_published(&wanted, bundle.dry_run, teller),
        None => manager.update(&bundle, teller),
    }
}

fn uninstall(manager: &Installer<System>, mut removal: Removal, json: bool) -> Result<Change, Problem> {
    let first = manager.uninstall(&removal);
    let asks = !json && io::stdin().is_terminal() && io::stderr().is_terminal();
    match first {
        Err(problem) if problem.code == Code::ConfirmationNeeded && removal.confirmed.is_none() && asks => {
            removal.confirmed = Some(typed(&problem, &manager.confirmation()));
            manager.uninstall(&removal)
        }
        answered => answered,
    }
}

fn typed(problem: &Problem, name: &str) -> String {
    let mut out = io::stderr();
    for line in &problem.details.files {
        drop(writeln!(out, "  {line}"));
    }
    drop(write!(out, "\nType {name} to delete all of it: "));
    drop(out.flush());
    let mut answer = String::new();
    drop(io::stdin().lock().read_line(&mut answer));
    answer.trim().to_owned()
}

fn folder_of(program: &Path) -> Option<PathBuf> {
    let managers = program.parent()?.parent()?;
    let root = managers.parent()?;
    (managers.file_name()? == "manager" && root.join("installation.json").is_file()).then(|| root.to_owned())
}

fn installer(folder: Option<&Path>) -> Result<Installer<System>, Problem> {
    let refused = |why: &str| Problem::new(Code::FolderRefused, why.to_owned());
    let set = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let home = set("HOME").ok_or_else(|| refused("HOME doesn't name your home folder."))?;
    let usual = || {
        let own = std::env::current_exe().ok().and_then(|program| folder_of(&program));
        own.unwrap_or_else(|| {
            set("XDG_DATA_HOME")
                .unwrap_or_else(|| home.join(".local/share"))
                .join("wordperch")
        })
    };
    let root = match folder {
        Some(folder) => std::path::absolute(folder).map_err(|error| refused(&format!("{error}.")))?,
        None => usual(),
    };
    let place =
        Place::at(&root).ok_or_else(|| refused(&format!("WordPerch can't be installed in {}.", root.display())))?;
    let outside = Outside {
        units: set("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home.join(".config"))
            .join("systemd/user"),
        commands: home.join(".local/bin"),
    };
    Ok(Installer::new(place, outside, System))
}

fn build(work: &Work) -> io::Result<()> {
    match work {
        Work::Pack {
            tree,
            manager,
            build,
            commit,
            processor,
            glibc,
            whats_new,
            output,
        } => {
            let news = whats_new
                .as_ref()
                .map_or_else(|| Ok(String::new()), std::fs::read_to_string)?;
            let news: Vec<String> = news
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect();
            let versions: Vec<u64> = bundle::database_versions();
            let (Some(oldest), Some(newest)) = (versions.first(), versions.last()) else {
                return Err(io::Error::other("there are no migrations"));
            };
            let contents = Contents {
                tree,
                manager,
                version: VERSION.trim(),
                build: *build,
                commit,
                system: "linux",
                processor,
                glibc,
                database: Database {
                    oldest: *oldest,
                    newest: *newest,
                },
                whats_new: &news,
            };
            bundle::pack(&contents, output).map(drop)
        }
        Work::List {
            bundle,
            under,
            key,
            before,
            blocked,
            output,
        } => releases::make(bundle, under, key, before.as_deref(), blocked.as_deref())
            .and_then(|list| releases::write(&list, output)),
        Work::Sign {
            file,
            signature,
            output,
        } => bundle::sign(file, signature, output),
    }
}

#[cfg(test)]
mod tests {
    use wordperch_manager_api::{Check, Checkup, Finding};

    use super::*;

    #[test]
    fn a_checkup_that_found_something_broken_has_its_own_exit_status() {
        let after = |finding| {
            let checkup = Checkup::new("/home/ada/wordperch".to_owned(), vec![finding]);
            status(&Answer::done("doctor", Answered::Checkup(checkup)))
        };
        let stopped = || Problem::new(Code::ServerStopped, "The server is stopped.");
        assert_eq!(after(Finding::broken(Check::Service, stopped())), 8);
        assert_eq!(after(Finding::notice(Check::Service, stopped())), 0);
        assert_eq!(after(Finding::good(Check::Service, "The server is running.")), 0);
        assert_eq!(status(&Answer::failed("doctor", stopped())), 7);
    }
}
