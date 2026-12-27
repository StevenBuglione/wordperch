use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;

use wordperch_address_api::program::is_link;
use wordperch_manager_api::{
    AgentAccess, Answered, Change, Checkup, Condition, Connection, Entry, KeptWrites, Logs, Need, Note, Outcome,
    PartState, Problem, Release, Service, SetupState, Shelves, Status, Updates,
};

use crate::picture::Picture;

pub(crate) const WHO: &str = "
Phones need a secure address. WordPerch can make one with your own Tailscale account, which is free for personal use.
Who will use this server?

  1. Just my devices. Each one needs the Tailscale app, signed in to your account.
  2. Family too. Their phones need no other app, but anyone on the internet can then reach the sign-in page.
  3. Not now. The server works in a browser on this computer.

The certificate comes from Let's Encrypt, so choosing 1 or 2 accepts its terms: https://letsencrypt.org/repository/
The address, with a random name and your Tailscale network's name, is listed publicly with the certificate.
If you already have an address, press Ctrl+C and run: wordperch setup --address <https address>

Press Enter for 1, or type 2 or 3: ";
const IN_THE_APP: &str = "Scan this in the WordPerch app";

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
        Outcome::TookOver => format!("{to} took the place of {from}."),
        Outcome::GaveBack => format!("The server from before runs again: {to}."),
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
        kept_writes(out, kept, since(change.outcome))?;
        if let Some(command) = &kept.add_back {
            writeln!(out, "Add them to this version with:\n  {command}")?;
        }
    }
    notes(out, &change.notes)
}

fn kept_writes(out: &mut dyn Write, kept: &KeptWrites, since: &str) -> io::Result<()> {
    let file = kept.file.as_ref().unwrap_or(&kept.folder);
    let tvs = match kept.tvs_signed_out {
        0 => String::new(),
        1 => "\n1 TV was signed out, because this version can't keep it from using your AI. Connect it again if you want to.\n".to_owned(),
        count => format!(
            "\n{count} TVs were signed out, because this version can't keep them from using your AI. Connect them again if you want to.\n"
        ),
    };
    write!(out, "{tvs}")?;
    let Some(brought) = kept.brought else {
        writeln!(out, "\n{}\n  {file}", saved(kept.writes, since))?;
        for line in &kept.left_out {
            writeln!(out, "{line}")?;
        }
        return if kept.writes == Some(0) {
            Ok(())
        } else {
            writeln!(
                out,
                "The file may leave things out. The newer data beside it has everything."
            )
        };
    };
    match brought {
        0 => writeln!(out, "\nNothing readers wrote since {since} had to be added.")?,
        1 => writeln!(out, "\n1 thing readers wrote since {since} is in this version too.")?,
        count => writeln!(
            out,
            "\n{count} things readers wrote since {since} are in this version too."
        )?,
    }
    if !kept.left_out.is_empty() {
        writeln!(out, "Not in this version:")?;
        for line in &kept.left_out {
            writeln!(out, "  {line}")?;
        }
    }
    writeln!(out, "Everything from that time is saved here:\n  {file}")
}

fn since(outcome: Outcome) -> &'static str {
    if outcome == Outcome::GaveBack {
        "the switch"
    } else {
        "the update"
    }
}

fn saved(writes: Option<u64>, since: &str) -> String {
    match writes {
        Some(0) => format!("Readers wrote nothing since {since}. The newer data is kept here:"),
        Some(1) => format!("1 thing readers wrote since {since} isn't in this version. It is saved here:"),
        Some(count) => {
            format!("{count} things readers wrote since {since} aren't in this version. They are saved here:")
        }
        None => format!("What was written since {since} is in the newer data, kept here:"),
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
    if let Some(folder) = &status.took_over {
        writeln!(
            out,
            "\nIt took the place of the server in {folder}. `wordperch takeover --go-back` returns to that one."
        )?;
    }
    if let Some(previous) = &status.previous {
        writeln!(out, "\n`wordperch rollback` returns to {}.", previous.words())?;
    }
    notes(out, &status.notes)
}

fn updates(out: &mut dyn Write, updates: &Updates) -> io::Result<()> {
    let Some(folder) = &updates.folder else {
        writeln!(
            out,
            "New versions come from a file you name. To update from the app, choose WordPerch's releases or a folder:"
        )?;
        return writeln!(
            out,
            "  wordperch updates --releases\n  wordperch updates --from <folder>"
        );
    };
    writeln!(out, "New versions come from {folder}.")?;
    let Some(newer) = &updates.newer else {
        return writeln!(
            out,
            "There is no newer one there that is signed with a key this installation trusts."
        );
    };
    writeln!(out, "{} is there. An admin can update in the app.", newer.words())?;
    for line in &updates.whats_new {
        writeln!(out, "  {line}")?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Window {
    None,
    Columns(usize),
}

pub(crate) fn window(screen: &(impl IsTerminal + AsFd)) -> Window {
    let plain = std::env::var_os("TERM").is_none_or(|kind| kind == "dumb");
    if plain || !screen.is_terminal() {
        return Window::None;
    }
    let columns = rustix::termios::tcgetwinsize(screen).map_or(0, |size| usize::from(size.ws_col));
    Window::Columns(if columns == 0 { 80 } else { columns })
}

fn connection(out: &mut dyn Write, made: &Connection, window: Window) -> io::Result<()> {
    code_and_link(out, &made.link, made.phone.then_some(IN_THE_APP), window)?;
    notes(out, &made.notes)
}

fn code_and_link(out: &mut dyn Write, link: &str, scan: Option<&str>, window: Window) -> io::Result<()> {
    if let Some(scan) = scan
        && let Window::Columns(columns) = window
        && let Some(picture) = Picture::of(link)
    {
        if picture.width() > columns {
            writeln!(
                out,
                "Make this window at least {} columns wide and run this again to see the QR code.\n",
                picture.width()
            )?;
        } else {
            writeln!(out, "{}", picture.drawn())?;
            writeln!(out, "{scan}, or open the link in a browser:")?;
        }
    }
    writeln!(out, "  {link}")
}

pub(crate) fn need(out: &mut dyn Write, need: &Need, window: Window) -> io::Result<()> {
    writeln!(out, "{}\n", need.reason)?;
    let scan = match (need.phone, &need.code) {
        (true, _) => Some(IN_THE_APP),
        (false, Some(_)) => Some("Scan this with the admin's phone"),
        (false, None) if is_link(&need.link) => Some("Scan this with your phone's camera"),
        (false, None) => None,
    };
    code_and_link(out, &need.link, scan, window)?;
    if let Some(code) = &need.code {
        writeln!(
            out,
            "\nOr type this code in the app, in Your server, Advanced, API keys:\n  {code}"
        )?;
    }
    if need.holds_code {
        writeln!(out, "\nThe link works once, for 15 minutes.")?;
    }
    Ok(())
}

pub(crate) fn shelves(out: &mut dyn Write, found: &Shelves) -> io::Result<()> {
    if found.folders.is_empty() {
        writeln!(out, "No folder with books was found in your home folder.")?;
    } else {
        writeln!(out, "Folders with books:")?;
    }
    for (number, folder) in found.folders.iter().enumerate() {
        let word = if folder.books == 1 { "book" } else { "books" };
        writeln!(out, "  {}. {} ({} {word})", number + 1, folder.folder, folder.books)?;
    }
    if let Some(kavita) = &found.kavita {
        writeln!(
            out,
            "Kavita answers at {kavita}. Connect it in the app, with your Kavita key."
        )?;
    }
    Ok(())
}

fn setup(out: &mut dyn Write, state: &SetupState, window: Window) -> io::Result<()> {
    let is_plan = state.parts.iter().any(|part| part.state == PartState::Planned);
    let headline = match (is_plan, state.finished) {
        (true, _) => "Nothing has changed. This is what would happen:",
        (false, true) => "WordPerch is ready.",
        (false, false) => "Setup isn't finished yet. Run wordperch setup to continue.",
    };
    writeln!(out, "{headline}\n")?;
    for part in &state.parts {
        let mark = match part.state {
            PartState::Done => "ok",
            PartState::Planned => "will",
            PartState::Waiting => "to do",
            PartState::Later => "later",
        };
        writeln!(out, "{mark:>5}  {}", part.message)?;
    }
    if let Some(found) = &state.shelves {
        writeln!(out)?;
        shelves(out, found)?;
    }
    if let Some(person) = &state.person {
        writeln!(out)?;
        need(out, person, window)?;
    }
    notes(out, &state.notes)
}

fn checkup(out: &mut dyn Write, checkup: &Checkup) -> io::Result<()> {
    let headline = if checkup.healthy {
        "WordPerch works."
    } else {
        "Something needs attention."
    };
    writeln!(out, "{headline}\n")?;
    for found in &checkup.findings {
        let mark = match found.condition {
            Condition::Good => "ok",
            Condition::Fixed => "fixed",
            Condition::Notice => "note",
            Condition::Broken => "wrong",
            Condition::Unknown => "?",
        };
        writeln!(out, "{mark:>5}  {}", found.message)?;
        let Some(problem) = found.problem.as_ref().filter(|_| found.condition != Condition::Fixed) else {
            continue;
        };
        writeln!(out, "       {}", problem.cause)?;
        for file in &problem.details.files {
            writeln!(out, "         {file}")?;
        }
        for way in [&problem.fix, &found.link].into_iter().flatten() {
            writeln!(out, "         {way}")?;
        }
    }
    Ok(())
}

fn ago(at: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX));
    let minutes = now.saturating_sub(at).max(0) / 60_000;
    match minutes {
        0 => "just now".to_owned(),
        1..=59 => format!("{minutes} min ago"),
        60..=2879 => format!("{} h ago", minutes / 60),
        _ => format!("{} days ago", minutes / 1440),
    }
}

fn logs(out: &mut dyn Write, logs: &Logs) -> io::Result<()> {
    if logs.entries.is_empty() {
        return writeln!(out, "The server has recorded no problems.");
    }
    for found in &logs.entries {
        entry(out, found)?;
    }
    if logs.entries.iter().all(|found| found.more.is_none()) {
        writeln!(out, "\nFor more about one of them:\n  wordperch logs <number>")?;
    }
    Ok(())
}

fn entry(out: &mut dyn Write, found: &Entry) -> io::Result<()> {
    let from = if found.from_device { ", on a device" } else { "" };
    let times = if found.times == 1 {
        String::new()
    } else {
        format!(", {} times", found.times)
    };
    writeln!(
        out,
        "{:>6}  {} ({}{times}{from})",
        found.number,
        found.message,
        ago(found.last)
    )?;
    let Some(more) = &found.more else {
        return Ok(());
    };
    for line in more.names.iter().chain(&more.places) {
        writeln!(out, "        {line}")?;
    }
    let versions: Vec<&str> = [more.app.as_deref(), more.system.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    writeln!(out, "        server {} {}", more.server, versions.join(", "))?;
    for step in &more.before {
        writeln!(
            out,
            "        before: {} ({}, {})",
            step.message,
            step.name,
            ago(step.at)
        )?;
    }
    Ok(())
}

fn agent(out: &mut dyn Write, access: &AgentAccess, window: Window) -> io::Result<()> {
    if let Some(person) = &access.person {
        return need(out, person, window);
    }
    writeln!(out, "{} can look after {}.", access.name, access.server)?;
    if let Some(ends) = access.ends_at {
        writeln!(out, "The access ends in {}.", days_until(ends))?;
    }
    writeln!(out, "An admin can remove it at any time in the app, under API keys.")
}

fn days_until(ends: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
    match ends.saturating_sub(now).max(0) / 86_400 {
        0 => "less than a day".to_owned(),
        1 => "1 day".to_owned(),
        days => format!("{days} days"),
    }
}

pub(crate) fn answer(out: &mut dyn Write, answered: &Answered) -> io::Result<()> {
    match answered {
        Answered::Status(found) => status(out, found),
        Answered::Setup(state) => setup(out, state, window(&io::stdout())),
        Answered::Change(done) => change(out, done),
        Answered::Connection(made) => connection(out, made, window(&io::stdout())),
        Answered::Agent(access) => agent(out, access, window(&io::stdout())),
        Answered::Reply(answer) => writeln!(out, "{:#}", answer.reply),
        Answered::Forgotten(gone) if gone.forgotten => writeln!(
            out,
            "This computer's access to {} is deleted. An admin can also remove it in the app, under API keys.",
            gone.server
        ),
        Answered::Forgotten(gone) => writeln!(out, "This computer has no access to {}.", gone.server),
        Answered::Checkup(found) => checkup(out, found),
        Answered::Logs(found) => logs(out, found),
        Answered::Updates(answer) => updates(out, answer),
    }
}

pub(crate) fn problem(out: &mut dyn Write, problem: &Problem) -> io::Result<()> {
    writeln!(out, "{}\n{}", problem.message, problem.cause)?;
    for file in &problem.details.files {
        writeln!(out, "  {file}")?;
    }
    if let Some(kept) = &problem.details.kept {
        kept_writes(out, kept, since(Outcome::WentBack))?;
    }
    if let Some(fix) = &problem.fix {
        writeln!(out, "Try:\n  {fix}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use wordperch_manager_api::{Check, Code, Finding};

    use super::*;

    fn made(phone: bool) -> Connection {
        Connection {
            link: "https://books.example.com/reader/#/setup?code=secret".to_owned(),
            needs_owner: true,
            expires_at: Some(1),
            phone,
            notes: Vec::new(),
        }
    }

    fn said(made: &Connection, window: Window) -> String {
        let mut out = Vec::new();
        connection(&mut out, made, window).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn going_back_says_what_came_along_what_did_not_and_which_tvs_were_signed_out() {
        let mut kept = KeptWrites {
            folder: "/kept".to_owned(),
            file: Some("/kept/writes.json".to_owned()),
            writes: Some(3),
            add_back: None,
            brought: Some(2),
            left_out: vec!["loans: new ones have to be set up again (1)".to_owned()],
            tvs_signed_out: 1,
        };
        let says = |kept: &KeptWrites| {
            let mut out = Vec::new();
            kept_writes(&mut out, kept, "the update").unwrap();
            String::from_utf8(out).unwrap()
        };
        let text = says(&kept);
        for words in [
            "1 TV was signed out, because this version can't keep it from using your AI. Connect it again if you want to.",
            "2 things readers wrote since the update are in this version too.",
            "Not in this version:\n  loans: new ones have to be set up again (1)",
            "/kept/writes.json",
        ] {
            assert!(text.contains(words), "{words}: {text}");
        }
        kept.tvs_signed_out = 0;
        assert!(!says(&kept).contains("TV"));
    }

    #[test]
    fn the_picture_is_only_for_a_window_that_can_show_it_and_the_link_is_always_there() {
        let (link, blocks) = ("https://books.example.com/reader/#/setup?code=secret", '\u{2584}');
        for (phone, window, drawn) in [
            (true, Window::Columns(80), true),
            (true, Window::Columns(30), false),
            (true, Window::None, false),
            (false, Window::Columns(80), false),
        ] {
            let text = said(&made(phone), window);
            assert_eq!(text.contains(blocks), drawn, "{phone} {window:?}");
            assert!(text.contains(link), "{phone} {window:?}");
        }
        assert!(said(&made(true), Window::Columns(30)).contains("columns wide"));
    }

    #[test]
    fn a_checkup_reads_top_down_with_what_to_do_under_each_problem() {
        let mut mended = Finding::broken(
            Check::Service,
            Problem::new(Code::ServerStopped, "The server is stopped."),
        );
        mended.condition = Condition::Fixed;
        let waiting = Problem::new(Code::ApprovalWaiting, "Maps is waiting for your approval.");
        let findings = vec![
            Finding::notice(Check::Plugins, waiting).at("https://books.example.com/reader/#/admin/plugins"),
            mended,
            Finding::broken(
                Check::Backups,
                Problem::new(Code::BackupFailed, "The last backup didn't finish."),
            ),
            Finding::good(Check::Database, "The database is whole."),
        ];
        let mut out = Vec::new();
        checkup(&mut out, &Checkup::new("/home/ada/wordperch".to_owned(), findings)).unwrap();
        let text = String::from_utf8(out).unwrap();
        let mut rest = text.as_str();
        for next in [
            "Something needs attention.",
            "   ok  The database is whole.",
            "fixed  The server is stopped.",
            " note  Maps is waiting for your approval.",
            "https://books.example.com/reader/#/admin/plugins",
            "wrong  The last backup didn't finish.",
            "wordperch backup now",
        ] {
            rest = rest
                .split_once(next)
                .unwrap_or_else(|| panic!("no {next:?} in order: {text}"))
                .1;
        }
        assert!(
            !text.contains("wordperch start"),
            "a mended problem needs nothing: {text}"
        );
    }
}
