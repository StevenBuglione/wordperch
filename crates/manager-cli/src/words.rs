use std::io::{self, Write};

use wordperch_manager_api::{Answered, Change, Note, Outcome, Problem, Release, Service, Status};

fn version(release: Option<&Release>) -> String {
    release.map_or_else(|| "WordPerch".to_owned(), Release::words)
}

fn headline(change: &Change) -> String {
    let (from, to) = (version(change.from.as_ref()), version(change.to.as_ref()));
    match change.outcome {
        Outcome::Installed => format!("{to} is installed in {}.", change.folder),
        Outcome::AlreadyInstalled => format!("{to} is installed already."),
        Outcome::Updated => format!("Updated to {to}."),
        Outcome::AlreadyCurrent => format!("{to} is already the version installed."),
        Outcome::WentBack => format!("Went back to {to}."),
        Outcome::Started => format!("{to} is running."),
        Outcome::AlreadyRunning => format!("{to} is running already."),
        Outcome::Stopped => format!("{to} is stopped."),
        Outcome::AlreadyStopped => format!("{to} is stopped already."),
        Outcome::Uninstalled => format!("{from} is uninstalled."),
        Outcome::NothingInstalled => format!("WordPerch isn't installed in {}.", change.folder),
        Outcome::Planned => "Nothing has changed. This is what would happen:".to_owned(),
    }
}

fn notes(out: &mut dyn Write, notes: &[Note]) -> io::Result<()> {
    for note in notes {
        writeln!(out, "\n{}", note.message)?;
        if let Some(fix) = &note.fix {
            writeln!(out, "  {fix}")?;
        }
    }
    Ok(())
}

fn change(out: &mut dyn Write, change: &Change) -> io::Result<()> {
    writeln!(out, "{}", headline(change))?;
    if change.outcome == Outcome::Planned {
        for line in &change.plan {
            writeln!(out, "  {line}")?;
        }
    }
    if let Some(address) = &change.address {
        writeln!(out, "  {address}")?;
    }
    if let Some(kept) = &change.kept {
        writeln!(out, "\n{}", saved(kept.writes))?;
        writeln!(out, "  {}", kept.file.as_ref().unwrap_or(&kept.folder))?;
        if let Some(command) = &kept.add_back {
            writeln!(out, "Add them to this version with:\n  {command}")?;
        }
    }
    notes(out, &change.notes)
}

fn saved(writes: Option<u64>) -> String {
    match writes {
        Some(0) => "Readers wrote nothing since the update. The newer data is kept here:".to_owned(),
        Some(1) => "1 thing readers wrote since the update isn't in this version. It is saved here:".to_owned(),
        Some(count) => {
            format!("{count} things readers wrote since the update aren't in this version. They are saved here:")
        }
        None => "What was written since the update is in the newer data, kept here:".to_owned(),
    }
}

fn status(out: &mut dyn Write, status: &Status) -> io::Result<()> {
    if !status.installed {
        return writeln!(out, "WordPerch isn't installed in {}.", status.folder);
    }
    let state = match (status.service, status.ready) {
        (Service::Running, true) => "running",
        (Service::Running, false) | (Service::Starting, _) => "starting",
        (Service::Stopped, _) => "stopped",
        (Service::Failed, _) => "stopped after a failure",
        (Service::Missing, _) => "missing its service",
    };
    writeln!(out, "{} is {state}.", version(status.release.as_ref()))?;
    if let Some(address) = &status.address {
        writeln!(out, "  {address}")?;
    }
    writeln!(out, "  {}", status.folder)?;
    if let Some(operation) = &status.operation {
        if !operation.finished {
            writeln!(out, "\nA change is running: {}.", operation.step.words())?;
        } else if let Some(problem) = &operation.problem {
            writeln!(out, "\nThe last change didn't work out: {}", problem.message)?;
        }
    }
    if let Some(previous) = &status.previous {
        writeln!(out, "\n`wordperch rollback` returns to {}.", previous.words())?;
    }
    notes(out, &status.notes)
}

pub(crate) fn answer(out: &mut dyn Write, answered: &Answered) -> io::Result<()> {
    match answered {
        Answered::Status(found) => status(out, found),
        Answered::Change(done) => change(out, done),
    }
}

pub(crate) fn problem(out: &mut dyn Write, problem: &Problem) -> io::Result<()> {
    writeln!(out, "{}\n{}", problem.message, problem.cause)?;
    for file in &problem.details.files {
        writeln!(out, "  {file}")?;
    }
    if let Some(kept) = &problem.details.kept {
        writeln!(
            out,
            "{}\n  {}",
            saved(kept.writes),
            kept.file.as_ref().unwrap_or(&kept.folder)
        )?;
    }
    if let Some(fix) = &problem.fix {
        writeln!(out, "Try:\n  {fix}")?;
    }
    Ok(())
}
