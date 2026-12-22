mod act;
mod body;
mod cache;
mod change;
mod check;
mod cli;
mod desk;
mod detail;
mod fetch;
mod github;
mod model;
mod private;
#[cfg(test)]
mod tests;
mod view;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context as _;
use clap::Parser as _;
use serde_json::json;

use crate::act::Writer;
use crate::cache::{Cache, Snapshot};
use crate::cli::{Cli, Command, Read, Write};
use crate::github::{Gh, Transport};
use crate::model::Card;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let answer = Cache::open().and_then(|cache| run(&Gh, &cache, &cli));
    match answer {
        Ok(text) => {
            drop(std::io::stdout().write_all(text.as_bytes()));
            ExitCode::SUCCESS
        }
        Err(problem) => {
            drop(writeln!(std::io::stderr(), "board: {problem:#}"));
            ExitCode::FAILURE
        }
    }
}

fn run(github: &impl Transport, cache: &Cache, cli: &Cli) -> anyhow::Result<String> {
    let snapshot = || cache.snapshot(github, cli.fresh);
    let Some(command) = &cli.command else {
        let snapshot = snapshot()?;
        let findings = check::open(&snapshot.cards).iter().map(|f| f.issues.len()).sum();
        return Ok(view::overview(&snapshot, findings));
    };
    let read = match command {
        Command::Read(read) => read,
        Command::Write(command) => return write(github, cache, cli, command),
    };
    match read {
        Read::Next(next) => {
            let snapshot = snapshot()?;
            let cards = view::ready(&snapshot, &next.area);
            if next.json {
                view::json(&cards, next.limit)
            } else {
                Ok(view::next(&cards, next.limit))
            }
        }
        Read::List(list) => {
            let snapshot = snapshot()?;
            let cards = view::listed(&snapshot, list);
            if list.json {
                view::json(&cards, list.limit)
            } else {
                Ok(view::list(&cards, list.limit))
            }
        }
        Read::Show(show) => detail::show(github, show),
        Read::Tree { root } => view::tree(&snapshot()?, *root),
        Read::Check { paths, json } => checked(github, &snapshot()?, *paths, *json),
    }
}

fn write(github: &impl Transport, cache: &Cache, cli: &Cli, command: &Write) -> anyhow::Result<String> {
    let _held = cache.lock()?;
    let writer = Writer {
        github,
        cache,
        dry: cli.dry_run,
    };
    match command {
        Write::New(new) => {
            let snapshot = cache.snapshot(github, true)?;
            writer.file(new, &similar(&snapshot, &new.title))
        }
        Write::Set(set) => writer.set(set),
        Write::Claim { issue } => writer.claim(*issue),
        Write::Release { issue, why } => writer.release(*issue, why.as_deref()),
        Write::Block(blockers) => writer.block(blockers),
        Write::Unblock(blockers) => writer.unblock(blockers),
        Write::Tick { issue, criteria, undo } => writer.tick(*issue, criteria, !undo),
        Write::Edit(edit) => writer.edit(edit),
        Write::Comment { issue, text } => writer.comment(*issue, &act::text(text)?),
        Write::Close(close) => writer.close(close),
        Write::Reopen { issue, why } => writer.reopen(*issue, why),
    }
}

fn checked(github: &impl Transport, snapshot: &Snapshot, paths: bool, json: bool) -> anyhow::Result<String> {
    let mut findings = check::open(&snapshot.cards);
    findings.extend(check::closed(&fetch::cards(github, "CLOSED")?));
    let missing = if paths {
        check::missing_paths(&snapshot.cards, &root()?)
    } else {
        BTreeMap::new()
    };
    if json {
        let report = json!({ "findings": findings, "missing_paths": missing });
        return Ok(format!("{report}\n"));
    }
    Ok(check::report(&findings, &missing))
}

fn root() -> anyhow::Result<PathBuf> {
    let here = std::env::current_dir()?;
    here.ancestors()
        .find(|folder| folder.join(".git").exists())
        .map(Path::to_path_buf)
        .context("run --paths inside the WordPerch repository")
}

fn words(title: &str) -> BTreeSet<String> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() > 3)
        .map(str::to_owned)
        .collect()
}

fn similar<'a>(snapshot: &'a Snapshot, title: &str) -> Vec<&'a Card> {
    let wanted = words(title);
    snapshot
        .cards
        .values()
        .filter(|card| {
            let other = words(&card.title);
            let shared = wanted.intersection(&other).count();
            shared >= 2 && shared * 2 > wanted.len().min(other.len())
        })
        .take(6)
        .collect()
}
