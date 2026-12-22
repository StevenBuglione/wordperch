use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::model::{Area, Horizon, Priority, Status};

const EXAMPLES: &str = "Examples:
  tools/dev/board                                  what is happening, on one screen
  tools/dev/board next --area reader               what to pick up
  tools/dev/board list keyboard --status ready     find issues
  tools/dev/board show 215                         one issue, shortened
  tools/dev/board claim 312                        take it
  tools/dev/board tick 312 2 3                     mark criteria 2 and 3 done
  tools/dev/board close 312 --as done --why \"Merged in abc1234; checks pass.\"

Every writing command accepts --dry-run. Issues are public: writing needs the owner's authorization.";

#[derive(Parser)]
#[command(name = "board", bin_name = "tools/dev/board", about = "Reads and updates the WordPerch GitHub project in a few lines of text", after_help = EXAMPLES)]
pub(crate) struct Cli {
    #[arg(
        long,
        global = true,
        help = "Ask GitHub again instead of using the copy from the last 3 minutes"
    )]
    pub(crate) fresh: bool,
    #[arg(
        long,
        global = true,
        help = "Show what a writing command would change, and change nothing"
    )]
    pub(crate) dry_run: bool,
    #[command(subcommand)]
    pub(crate) command: Option<Command>,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    #[command(flatten)]
    Read(Read),
    #[command(flatten)]
    Write(Write),
}

#[derive(Subcommand)]
pub(crate) enum Read {
    #[command(about = "Issues ready to pick up, best first: release blockers, then Now, Next and Later")]
    Next(Next),
    #[command(about = "Open issues, one line each")]
    List(List),
    #[command(about = "One or more issues, shortened: fields, links, what it's for and the open criteria")]
    Show(Show),
    #[command(about = "Objectives and the open work under them")]
    Tree {
        #[arg(value_parser = number, help = "Start at this issue")]
        root: Option<u64>,
    },
    #[command(about = "What's inconsistent on the board, and how to fix it")]
    Check {
        #[arg(long, help = "Also find files that open issues name but this checkout does not have")]
        paths: bool,
        #[arg(long, help = "Machine-readable output")]
        json: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum Write {
    #[command(about = "File an issue and put it on the board")]
    New(New),
    #[command(about = "Change fields, title, parent, labels or milestone of one or more issues")]
    Set(Set),
    #[command(about = "Take a Ready issue: assigns it to you and moves it to In progress")]
    Claim {
        #[arg(value_parser = number)]
        issue: u64,
    },
    #[command(about = "Give an issue back: Ready again, or Blocked if something still blocks it")]
    Release {
        #[arg(value_parser = number)]
        issue: u64,
        #[arg(long, help = "What the next person needs to know, added as a comment")]
        why: Option<String>,
    },
    #[command(about = "Record that an issue waits for others, and move it to Blocked")]
    Block(Blockers),
    #[command(about = "Remove blockers from an issue")]
    Unblock(Blockers),
    #[command(about = "Mark acceptance criteria done, by the numbers `show` prints")]
    Tick {
        #[arg(value_parser = number)]
        issue: u64,
        #[arg(required = true)]
        criteria: Vec<usize>,
        #[arg(long, help = "Mark them open again")]
        undo: bool,
    },
    #[command(about = "Change an issue's text: replace one exact passage, add to the end, or replace it all")]
    Edit(Edit),
    #[command(about = "Comment on an issue")]
    Comment {
        #[arg(value_parser = number)]
        issue: u64,
        #[command(flatten)]
        text: Text,
    },
    #[command(about = "Close an issue with a reason, and name the work it unblocks")]
    Close(Close),
    #[command(about = "Reopen an issue into Backlog")]
    Reopen {
        #[arg(value_parser = number)]
        issue: u64,
        #[arg(long, help = "Why, added as a comment")]
        why: String,
    },
}

#[derive(Args, Default)]
pub(crate) struct Filter {
    #[arg(long, ignore_case = true, value_delimiter = ',')]
    pub(crate) status: Vec<Status>,
    #[arg(long, ignore_case = true, value_delimiter = ',')]
    pub(crate) priority: Vec<Priority>,
    #[arg(long, ignore_case = true, value_delimiter = ',')]
    pub(crate) horizon: Vec<Horizon>,
    #[arg(long, ignore_case = true, value_delimiter = ',', help = "The board's Workstream")]
    pub(crate) area: Vec<Area>,
    #[arg(long)]
    pub(crate) label: Option<String>,
    #[arg(long, value_parser = number)]
    pub(crate) parent: Option<u64>,
    #[arg(long)]
    pub(crate) milestone: Option<String>,
    #[arg(long, help = "Only issues nobody is assigned to")]
    pub(crate) unassigned: bool,
}

#[derive(Args)]
pub(crate) struct Next {
    #[arg(long, ignore_case = true, value_delimiter = ',', help = "The board's Workstream")]
    pub(crate) area: Vec<Area>,
    #[arg(short = 'n', long, default_value_t = 10)]
    pub(crate) limit: usize,
    #[arg(long, help = "Machine-readable output")]
    pub(crate) json: bool,
}

#[derive(Args)]
pub(crate) struct List {
    #[arg(help = "Words the title must contain")]
    pub(crate) words: Vec<String>,
    #[command(flatten)]
    pub(crate) filter: Filter,
    #[arg(long, help = "Look for the words in the text too")]
    pub(crate) text: bool,
    #[arg(short = 'n', long, default_value_t = 40)]
    pub(crate) limit: usize,
    #[arg(long, help = "Machine-readable output, without the issues' text")]
    pub(crate) json: bool,
}

#[derive(Args)]
pub(crate) struct Show {
    #[arg(required = true, value_parser = number)]
    pub(crate) issues: Vec<u64>,
    #[arg(long, help = "The whole text")]
    pub(crate) full: bool,
    #[arg(long, help = "Only the sections whose heading contains this")]
    pub(crate) section: Option<String>,
    #[arg(long, value_name = "N", help = "The last N comments in full")]
    pub(crate) comments: Option<u8>,
    #[arg(long, help = "Machine-readable output")]
    pub(crate) json: bool,
}

#[derive(Args)]
pub(crate) struct Fields {
    #[arg(long, ignore_case = true)]
    pub(crate) status: Option<Status>,
    #[arg(long, ignore_case = true)]
    pub(crate) priority: Option<Priority>,
    #[arg(long, ignore_case = true)]
    pub(crate) horizon: Option<Horizon>,
    #[arg(long, ignore_case = true, help = "The board's Workstream")]
    pub(crate) area: Option<Area>,
    #[arg(long, help = "A milestone's name, or none")]
    pub(crate) milestone: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub(crate) label: Vec<String>,
    #[arg(long, value_parser = number)]
    pub(crate) parent: Option<u64>,
}

#[derive(Args)]
pub(crate) struct New {
    pub(crate) title: String,
    #[command(flatten)]
    pub(crate) text: Text,
    #[command(flatten)]
    pub(crate) fields: Fields,
    #[arg(long, help = "File it although open issues have similar titles")]
    pub(crate) distinct: bool,
}

#[derive(Args)]
pub(crate) struct Set {
    #[arg(required = true, value_parser = number)]
    pub(crate) issues: Vec<u64>,
    #[command(flatten)]
    pub(crate) fields: Fields,
    #[arg(long)]
    pub(crate) title: Option<String>,
    #[arg(long, conflicts_with = "parent")]
    pub(crate) no_parent: bool,
    #[arg(long, value_delimiter = ',')]
    pub(crate) unlabel: Vec<String>,
    #[arg(long, help = "Why, added as a comment. Needed for Blocked without a blocking issue")]
    pub(crate) why: Option<String>,
}

#[derive(Args)]
pub(crate) struct Blockers {
    #[arg(value_parser = number)]
    pub(crate) issue: u64,
    #[arg(long, required = true, value_parser = number, num_args = 1.., value_delimiter = ',')]
    pub(crate) by: Vec<u64>,
}

#[derive(Args)]
#[group(required = true, multiple = false)]
pub(crate) struct Text {
    #[arg(short = 'm', long)]
    pub(crate) message: Option<String>,
    #[arg(
        short = 'F',
        long,
        value_name = "FILE",
        help = "Read the text from a file, or - for standard input"
    )]
    pub(crate) file: Option<PathBuf>,
}

#[derive(Args)]
pub(crate) struct Edit {
    #[arg(value_parser = number)]
    pub(crate) issue: u64,
    #[arg(long, requires = "new", help = "Text that occurs exactly once")]
    pub(crate) old: Option<String>,
    #[arg(long, requires = "old", help = "What replaces it")]
    pub(crate) new: Option<String>,
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with = "old",
        help = "Add this file's text to the end"
    )]
    pub(crate) append: Option<PathBuf>,
    #[arg(long, value_name = "FILE", conflicts_with_all = ["old", "append"], help = "Replace the whole text")]
    pub(crate) body: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
pub(crate) enum Outcome {
    Done,
    NotPlanned,
}

#[derive(Args)]
pub(crate) struct Close {
    #[arg(value_parser = number)]
    pub(crate) issue: u64,
    #[arg(long = "as", value_name = "OUTCOME")]
    pub(crate) outcome: Outcome,
    #[arg(long, help = "The evidence or the reason, added as a comment")]
    pub(crate) why: String,
    #[arg(long, value_name = "ISSUE", value_parser = number, help = "The open issue that takes over what's left")]
    pub(crate) moved_to: Option<u64>,
}

fn number(text: &str) -> Result<u64, String> {
    text.trim_start_matches('#')
        .parse()
        .map_err(|_| format!("{text} is not an issue number"))
}
