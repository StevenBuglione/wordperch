use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use wordperch_manager_api::Tailscale;

const VERSION: &str = include_str!("../../../VERSION");

#[derive(Debug, Parser)]
#[command(
    name = "wordperch",
    version = VERSION.trim(),
    about = "Install, update and look after WordPerch on this computer",
    after_help = "The server's own commands work here too: admin, backup, plugins, agents and relay.",
    disable_help_subcommand = true,
    arg_required_else_help = true
)]
pub(crate) struct Line {
    #[arg(
        long,
        global = true,
        value_name = "FOLDER",
        help = "The installation's folder, when it isn't the usual one"
    )]
    pub(crate) folder: Option<PathBuf>,
    #[arg(long, global = true, help = "Answer with one JSON document")]
    pub(crate) json: bool,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Args)]
pub(crate) struct Source {
    #[arg(
        long,
        value_name = "BUNDLE",
        conflicts_with_all = ["version", "releases"],
        help = "Use this WordPerch bundle, a .tar file on this computer, instead of a release"
    )]
    pub(crate) file: Option<PathBuf>,
    #[arg(
        long,
        value_name = "VERSION",
        help = "Use this release, such as 0.2.0. The newest unless you name one"
    )]
    pub(crate) version: Option<String>,
    #[arg(
        long,
        value_name = "URL",
        help = "Take the release from this address, for a mirror or your own builds. It holds a signed releases.json"
    )]
    pub(crate) releases: Option<String>,
    #[arg(
        long,
        requires = "file",
        conflicts_with_all = ["version", "releases"],
        help = "Accept a bundle nobody signed, such as one you built yourself"
    )]
    pub(crate) unsigned: bool,
    #[arg(long, help = "Check everything and say what would happen, without doing it")]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct Guided {
    #[arg(
        long,
        value_name = "BUNDLE",
        help = "The WordPerch bundle, if WordPerch isn't installed yet"
    )]
    pub(crate) file: Option<PathBuf>,
    #[arg(
        long,
        value_name = "URL",
        conflicts_with = "file",
        help = "Take the release from this address, for a mirror or your own builds"
    )]
    pub(crate) releases: Option<String>,
    #[arg(long, help = "Accept a bundle nobody signed, such as one you built yourself")]
    pub(crate) unsigned: bool,
    #[arg(
        long,
        value_name = "FILE",
        help = "Also trust bundles signed with this cosign public key"
    )]
    pub(crate) key: Option<PathBuf>,
    #[arg(long, value_parser = clap::value_parser!(u16).range(1024..), help = "The port it answers on, 8785 unless you choose another")]
    pub(crate) port: Option<u16>,
    #[arg(
        long,
        value_name = "URL",
        help = "The secure address people use, such as https://books.example.com. The phone app needs one"
    )]
    pub(crate) address: Option<String>,
    #[arg(
        long,
        value_enum,
        value_name = "WHO",
        conflicts_with = "address",
        help = "Make a secure address with your own Tailscale account, for my-devices or for family too, or turn it off. Making one accepts the terms of Let's Encrypt"
    )]
    pub(crate) tailscale: Option<Who>,
    #[arg(
        long,
        value_name = "FOLDER",
        conflicts_with = "books_later",
        help = "A folder on this computer that holds books. WordPerch only reads it"
    )]
    pub(crate) books: Option<PathBuf>,
    #[arg(long, help = "Set up without books for now")]
    pub(crate) books_later: bool,
    #[arg(
        long,
        value_name = "FILE",
        help = "Read these answers from a JSON file. An option given here wins"
    )]
    pub(crate) config: Option<PathBuf>,
    #[arg(long, help = "Don't wait for the person. Give the link and stop")]
    pub(crate) no_wait: bool,
    #[command(flatten)]
    pub(crate) plan: Plan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Who {
    MyDevices,
    Family,
    Off,
}

impl From<Who> for Tailscale {
    fn from(who: Who) -> Self {
        match who {
            Who::MyDevices => Self::MyDevices,
            Who::Family => Self::Family,
            Who::Off => Self::Off,
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct Plan {
    #[arg(long, help = "Say what would happen, without doing it")]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    #[command(
        about = "Set WordPerch up from start to finish, and continue where it stopped",
        long_about = "Installs WordPerch if it isn't, starts it, adds your books and shows the link and QR code with which a person makes their account. Run it again at any time: it does only what is left."
    )]
    Setup(Box<Guided>),
    #[command(about = "Install WordPerch for you, without administrator rights")]
    Install {
        #[command(flatten)]
        source: Source,
        #[arg(long, value_parser = clap::value_parser!(u16).range(1024..), help = "The port it answers on, 8785 unless you choose another")]
        port: Option<u16>,
        #[arg(
            long,
            value_name = "FILE",
            help = "Also trust bundles signed with this cosign public key"
        )]
        key: Option<PathBuf>,
        #[arg(long, help = "Install without starting the server")]
        no_start: bool,
    },
    #[command(about = "Move to a newer version, and go back by itself if it doesn't work")]
    Update {
        #[command(flatten)]
        source: Source,
    },
    #[command(
        about = "Return to the version before the last update",
        long_about = "Returns to the version before the last update. If that update changed how the database is stored, the backup from just before it is put back and what readers wrote since is added: places, notes, the Notebook, chats and their settings. Accounts, libraries, plugins and server settings go back to how they were. New loans, automations and agreements with an AI service have to be set up again. A TV that may not use a reader's AI is signed out if the older version can't stop it. Whatever the older version can't store is named and kept in a file."
    )]
    Rollback {
        #[command(flatten)]
        plan: Plan,
    },
    #[command(
        about = "Take the place of a household server from before this manager, or go back to it",
        long_about = "Copies the old server's data while it runs, tries the new version on that copy, then stops the old server and starts the new one on the same port. The old folder stays as it is. If any step fails, the old server runs again. --go-back returns to it later, with what was taken away since still taken away."
    )]
    Takeover {
        #[arg(
            long,
            value_name = "FOLDER",
            required_unless_present = "go_back",
            conflicts_with = "go_back",
            help = "The old server's folder, such as ~/wordperch-stable"
        )]
        from: Option<PathBuf>,
        #[arg(
            long,
            value_name = "BUNDLE",
            required_unless_present = "go_back",
            conflicts_with = "go_back",
            help = "The WordPerch bundle, a .tar file on this computer"
        )]
        file: Option<PathBuf>,
        #[arg(long, help = "Accept a bundle nobody signed, such as one you built yourself")]
        unsigned: bool,
        #[arg(long, help = "Return to the old server")]
        go_back: bool,
        #[command(flatten)]
        plan: Plan,
    },
    #[command(
        about = "Show or choose where new versions come from",
        long_about = "Shows where new versions come from and the newest one there. With a folder or an address chosen, an admin updates from the app, and WordPerch updates by itself at night unless someone turns that off in the app. Only bundles signed with a key this installation trusts count."
    )]
    Updates {
        #[arg(
            long,
            value_name = "FOLDER",
            help = "Take new versions from the bundles in this folder"
        )]
        from: Option<PathBuf>,
        #[arg(
            long,
            value_name = "URL",
            num_args = 0..=1,
            default_missing_value = wordperch_manager::releases::RELEASES,
            conflicts_with = "from",
            help = "Take new versions from WordPerch's releases, or from the address you name"
        )]
        releases: Option<String>,
        #[arg(long, conflicts_with_all = ["from", "releases"], help = "Take new versions only from a file you name")]
        by_hand: bool,
    },
    #[command(about = "Show what is installed and whether it works")]
    Status,
    #[command(
        about = "Show the link and QR code that open WordPerch on a phone, with a new setup code if nobody owns it yet"
    )]
    Connect,
    #[command(about = "Find out what is wrong and what to do about it")]
    Doctor {
        #[arg(long, help = "Repair what is safe to repair, and start the server if it is stopped")]
        fix: bool,
    },
    #[command(about = "Show the problems the server recorded, without anything you read or wrote")]
    Logs {
        #[arg(value_name = "NUMBER", help = "Say more about one of them")]
        number: Option<i64>,
    },
    #[command(about = "Start the server")]
    Start {
        #[arg(long, value_parser = clap::value_parser!(u16).range(1024..), help = "Move the server to this port")]
        port: Option<u16>,
        #[command(flatten)]
        plan: Plan,
    },
    #[command(about = "Stop the server")]
    Stop {
        #[command(flatten)]
        plan: Plan,
    },
    #[command(about = "Remove WordPerch and keep your books and data")]
    Uninstall {
        #[arg(long, help = "Delete the books, data and backups too")]
        delete_data: bool,
        #[arg(
            long,
            value_name = "NAME",
            requires = "delete_data",
            help = "The folder's name, to confirm deleting the data"
        )]
        confirm: Option<String>,
        #[command(flatten)]
        plan: Plan,
    },
    #[command(about = "Let an AI agent on this computer look after a WordPerch server elsewhere")]
    Agent {
        #[command(subcommand)]
        work: AgentWork,
    },
    #[command(about = "Print instructions for an AI agent that looks after this server")]
    Skill,
    #[command(about = "Print the JSON Schema of every --json answer")]
    Schema,
    #[command(about = "Run one of the server's own commands", hide = true)]
    Server {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    #[command(hide = true)]
    Serve,
    #[command(hide = true)]
    HoldAddress,
    #[command(hide = true)]
    RenewServices,
    #[command(hide = true)]
    AnswerRequest,
    #[command(hide = true)]
    Resume,
    #[command(hide = true)]
    Bundle {
        #[command(subcommand)]
        work: Work,
    },
    #[command(external_subcommand)]
    Own(Vec<OsString>),
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentWork {
    #[command(about = "Ask an admin of the server to approve this agent, with a link and a QR code")]
    Connect {
        #[arg(value_name = "URL", help = "The server's address, such as https://books.example.com")]
        address: String,
        #[arg(
            long,
            value_name = "NAME",
            help = "The name the admin sees, this computer's unless you choose one"
        )]
        name: Option<String>,
        #[arg(long, help = "Don't wait for the admin. Give the link and stop")]
        no_wait: bool,
    },
    #[command(about = "Send one request to the server's own API, as the approved agent")]
    Call {
        #[arg(value_name = "URL", help = "The server's address")]
        address: String,
        #[arg(value_name = "METHOD", help = "GET, POST, PUT, PATCH or DELETE")]
        method: String,
        #[arg(value_name = "PATH", help = "The path, such as /api/v2/admin/overview")]
        path: String,
        #[arg(long, value_name = "JSON", help = "What to send, as JSON")]
        body: Option<String>,
    },
    #[command(about = "Delete this computer's access to the server")]
    Forget {
        #[arg(value_name = "URL", help = "The server's address")]
        address: String,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum Work {
    Pack {
        #[arg(long)]
        tree: PathBuf,
        #[arg(long)]
        manager: PathBuf,
        #[arg(long)]
        build: u32,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        processor: String,
        #[arg(long)]
        glibc: String,
        #[arg(long)]
        whats_new: Option<PathBuf>,
        #[arg(long)]
        output: PathBuf,
    },
    List {
        #[arg(long)]
        bundle: Vec<PathBuf>,
        #[arg(long, default_value = ".")]
        under: String,
        #[arg(long)]
        key: PathBuf,
        #[arg(long)]
        before: Option<PathBuf>,
        #[arg(long)]
        blocked: Option<PathBuf>,
        #[arg(long)]
        output: PathBuf,
    },
    Sign {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        signature: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
}

impl Command {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Setup(_) => "setup",
            Self::Skill => "skill",
            Self::Agent { .. } => "agent",
            Self::Install { .. } => "install",
            Self::Update { .. } => "update",
            Self::Rollback { .. } => "rollback",
            Self::Takeover { .. } => "takeover",
            Self::Updates { .. } => "updates",
            Self::Status => "status",
            Self::Connect => "connect",
            Self::Doctor { .. } => "doctor",
            Self::Logs { .. } => "logs",
            Self::Start { .. } => "start",
            Self::Stop { .. } => "stop",
            Self::Uninstall { .. } => "uninstall",
            Self::Schema => "schema",
            Self::Server { .. } | Self::Own(_) => "server",
            Self::Serve => "serve",
            Self::HoldAddress => "hold-address",
            Self::RenewServices => "renew-services",
            Self::AnswerRequest => "answer-request",
            Self::Resume => "resume",
            Self::Bundle { .. } => "bundle",
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;
    use wordperch_manager_api::Code;

    use super::*;

    #[test]
    fn the_command_line_is_sound() {
        Line::command().debug_assert();
    }

    #[test]
    fn the_servers_own_commands_pass_through_untouched() {
        let line = Line::try_parse_from(["wordperch", "admin", "password", "ada"]).unwrap();
        let Command::Own(args) = line.command else {
            panic!("admin belongs to the server");
        };
        assert_eq!(args, ["admin", "password", "ada"]);
    }

    #[test]
    fn every_command_the_catalogue_names_exists() {
        let commands: Vec<&str> = Code::ALL
            .iter()
            .filter_map(|code| code.fix())
            .flat_map(|fix| fix.split(" && "))
            .filter_map(|fix| fix.trim_start_matches("./").strip_prefix("wordperch"))
            .collect();
        assert!(commands.len() > 10);
        for command in commands {
            let command = command
                .replace("<bundle>", "x.tar")
                .replace("<another port>", "8800")
                .replace("<folder>", "/books")
                .replace("<https address>", "https://books.example.com");
            match Line::try_parse_from(std::iter::once("wordperch").chain(command.split_whitespace())) {
                Ok(line) => assert!(
                    !matches!(&line.command, Command::Own(args) if args.first().is_none_or(|word| word != "backup")),
                    "{command}"
                ),
                Err(error) => assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp, "{command}: {error}"),
            }
        }
    }

    #[test]
    fn deleting_data_is_never_confirmed_by_accident() {
        assert!(Line::try_parse_from(["wordperch", "uninstall", "--confirm", "wordperch"]).is_err());
        assert!(Line::try_parse_from(["wordperch", "install", "--file", "x", "--port", "80"]).is_err());
    }

    #[test]
    fn a_list_of_releases_is_made_with_every_option() {
        let words = "wordperch bundle list --bundle a.tar --bundle b.tar --under ../v1 --key k --before l --output o";
        let line = Line::try_parse_from(words.split(' ')).unwrap();
        let Command::Bundle {
            work: Work::List { bundle, under, .. },
        } = line.command
        else {
            panic!("not a list")
        };
        assert_eq!((bundle.len(), under.as_str()), (2, "../v1"));
        assert_eq!(line.folder, None);
    }

    #[test]
    fn a_release_and_a_file_are_never_mixed() {
        let reads = |words: &str| Line::try_parse_from(words.split(' ')).is_ok();
        for sound in [
            "wordperch install",
            "wordperch update --version 0.2.0",
            "wordperch update --releases https://books.example.com/wordperch",
            "wordperch updates --releases",
            "wordperch updates --releases https://books.example.com/wordperch",
        ] {
            assert!(reads(sound), "{sound}");
        }
        for mixed in [
            "wordperch install --file x.tar --version 0.2.0",
            "wordperch update --file x.tar --releases https://a.example.com",
            "wordperch update --unsigned",
            "wordperch install --releases https://a.example.com --unsigned",
            "wordperch updates --releases --by-hand",
        ] {
            assert!(!reads(mixed), "{mixed}");
        }
    }
}
