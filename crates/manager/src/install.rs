use std::fs;
use std::io;
use std::path::Path;

use wordperch_manager_api::{Change, Code, Install, Kind, Note, Outcome, Problem, Progress, Release, Step, Watch};

use crate::files::{own_folder, private_folder};
use crate::record::Installation;
use crate::{COMMAND, Host, Installer, Lock, SERVICE, failed};

const PORT: u16 = 8785;
const KNOWN: [&str; 15] = [
    "address",
    "backups",
    "current",
    "data",
    "downloads",
    "installation.json",
    "installation.json.next",
    "kept",
    "lock",
    "manager",
    "operation.json",
    "releases",
    "settings.env",
    "work",
    "updates",
];

pub(crate) fn note(message: impl Into<String>, fix: Option<&str>, needs_person: bool) -> Note {
    Note {
        message: message.into(),
        fix: fix.map(str::to_owned),
        needs_person,
    }
}

impl<H: Host> Installer<H> {
    pub(crate) fn change(&self, outcome: Outcome, to: Option<Release>) -> Change {
        Change {
            outcome,
            folder: self.place.shown(),
            address: None,
            from: None,
            to,
            kept: None,
            plan: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub(crate) fn check_person(&self) -> Result<(), Problem> {
        if self.host.is_root() {
            return Err(Problem::new(Code::RunningAsRoot, "WordPerch doesn't install for root."));
        }
        self.host.check_services()
    }

    pub(crate) fn check_folder(&self) -> Result<(), Problem> {
        let refused = |why: String| {
            Problem::new(
                Code::FolderRefused,
                format!("WordPerch can't use {}: {why}.", self.place.shown()),
            )
        };
        let root = self.place.root();
        match fs::symlink_metadata(root) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(refused(error.to_string())),
            Ok(_) if !own_folder(root) => return Err(refused("it isn't a folder that belongs to you".to_owned())),
            Ok(_) => {}
        }
        for entry in fs::read_dir(root).map_err(|error| refused(error.to_string()))? {
            let name = entry.map_err(|error| refused(error.to_string()))?.file_name();
            if !name.to_str().is_some_and(|name| KNOWN.contains(&name)) {
                return Err(refused(format!("it already holds {}", name.to_string_lossy())));
            }
        }
        Ok(())
    }

    pub(crate) fn install_bundle(&self, request: &Install, watch: &dyn Watch) -> Result<Change, Problem> {
        self.check_person()?;
        self.check_folder()?;
        self.check_units()?;
        let held = self.record()?;
        let given = request.key.as_deref().map(crate::read_key).transpose()?;
        let own_key = given.or_else(|| held.as_ref().and_then(|record| record.own_key.clone()));
        let mut bundle = self.open_bundle(&request.bundle, own_key.as_deref())?;
        let release = bundle.manifest.release(bundle.is_local());
        if let Some(record) = held.as_ref().filter(|record| record.complete) {
            return self.already_installed(record, &release, request);
        }
        let port = request
            .port
            .or_else(|| held.as_ref().map(|record| record.port))
            .unwrap_or(PORT);
        if !self.host.is_port_free(port) {
            let downloaded = request.bundle.file.starts_with(self.place.downloads());
            let from = if downloaded {
                String::new()
            } else {
                format!(" --file {}", request.bundle.file.display())
            };
            return Err(
                Problem::new(Code::PortInUse, format!("Port {port} is in use by another program."))
                    .fixed_by(format!("wordperch install{from} --port <another port>")),
            );
        }
        self.check_space(bundle.manifest.unpacked_bytes())?;
        bundle.check_contents()?;
        if request.bundle.dry_run {
            return Ok(self.planned_install(&release, port, request.start));
        }
        private_root(self.place.root()).map_err(|error| failed("make its folder", &error))?;
        let _lock = Lock::alone(&self.place.lock())
            .map_err(|error| failed("lock the installation", &error))?
            .ok_or_else(|| self.busy())?;
        let mut record = held.unwrap_or_else(|| Installation::new(port, None));
        record.port = port;
        record.own_key = own_key;
        record.units = crate::units::all(&self.place, &self.outside)
            .map(|(path, _)| path)
            .to_vec();
        record.add(&release);
        self.save(&record)?;
        watch.told(&Progress::of(Kind::Install, Step::Unpack));
        self.unpack(&mut bundle, &release.name)?;
        let notes = self.set_up(&mut record, &release)?;
        let mut change = self.change(Outcome::Installed, Some(release.clone()));
        change.address = Some(self.address(&record)?);
        if request.start {
            watch.told(&Progress::of(Kind::Install, Step::Start));
            self.start_and_check(&record, &release).map_err(|why| not_ready(&why))?;
        }
        change.notes = notes;
        Ok(change)
    }

    pub(crate) fn already_installed(
        &self,
        record: &Installation,
        release: &Release,
        request: &Install,
    ) -> Result<Change, Problem> {
        let current = self.current(record)?;
        if current.name != release.name {
            return Err(Problem::new(
                Code::OtherVersionInstalled,
                format!("{} is installed in {} already.", current.words(), self.place.shown()),
            )
            .fixed_by(if request.bundle.file.as_os_str().is_empty() {
                "wordperch update".to_owned()
            } else {
                format!("wordperch update --file {}", request.bundle.file.display())
            }));
        }
        if request.port.is_some_and(|port| port != record.port) {
            return Err(Problem::new(
                Code::OtherVersionInstalled,
                format!("WordPerch is installed already, on port {}.", record.port),
            )
            .because("Installing again doesn't change the port. Uninstalling keeps your books and data, so you can install again with another port.")
            .fixed_by("wordperch uninstall"));
        }
        let mut change = self.change(Outcome::AlreadyInstalled, Some(current.clone()));
        change.address = Some(self.address(record)?);
        if request.start && !request.bundle.dry_run {
            self.start_and_check(record, &current).map_err(|why| not_ready(&why))?;
        }
        Ok(change)
    }

    fn planned_install(&self, release: &Release, port: u16, start: bool) -> Change {
        let mut change = self.change(Outcome::Planned, Some(release.clone()));
        let command = self.outside.commands.join(COMMAND);
        change.plan = vec![
            format!("Unpack {} into {}", release.words(), self.place.shown()),
            format!("Add the wordperch command at {}", command.display()),
            format!("Add its services for your user in {}", self.outside.units.display()),
            "Set the server to start with the computer".to_owned(),
        ];
        if self.place.state().join(wordperch_store::DATABASE_FILE).exists() {
            change
                .plan
                .insert(1, "Use the books and data already in that folder".to_owned());
        }
        if start {
            change.plan.push(format!("Start the server on port {port}"));
        }
        change
    }

    fn set_up(&self, record: &mut Installation, release: &Release) -> Result<Vec<Note>, Problem> {
        for folder in [self.place.data(), self.place.state()] {
            private_folder(&folder).map_err(|error| failed("make the data folder", &error))?;
        }
        self.adopt_manager(record, release)?;
        self.make_key(record, release)?;
        self.point_to(release)?;
        self.write_units()?;
        self.host.enable(SERVICE)?;
        let mut notes = self.finish_installing(record)?;
        notes.push(note(
            "To set it up, and to connect a phone:",
            Some("wordperch setup"),
            true,
        ));
        Ok(notes)
    }

    pub(crate) fn finish_installing(&self, record: &mut Installation) -> Result<Vec<Note>, Problem> {
        let mut notes = Vec::new();
        for folder in [
            self.place.data(),
            self.place.state(),
            self.place.assets(),
            self.place.assets().join("originals"),
            self.place.plugins(),
            self.place.backups(),
            self.place.kept(),
        ] {
            private_folder(&folder).map_err(|error| failed("make the data folder", &error))?;
        }
        if let Some(problem) = self.add_command(record)? {
            notes.push(problem);
        }
        if !self.host.starts_with_computer() && !self.host.start_with_computer() {
            notes.push(note(
                "WordPerch starts when you sign in. To start it with the computer, an administrator has to allow it once.",
                Some("sudo loginctl enable-linger \"$USER\""),
                true,
            ));
        }
        record.complete = true;
        self.save(record)?;
        self.tell_all();
        Ok(notes)
    }

    fn make_key(&self, record: &Installation, release: &Release) -> Result<(), Problem> {
        let key = self.place.key();
        if key.exists() {
            return Ok(());
        }
        if self.place.state().join(wordperch_store::DATABASE_FILE).exists() {
            return Err(Problem::new(
                Code::RecordUnreadable,
                format!("There is a WordPerch database here but not its key, {}.", key.display()),
            )
            .because("Sign-ins and connections in that database can't be read without its key. Put the key back, or move the data folder away to begin again."));
        }
        let run = self.server(record, release, &["admin".into(), "init-key".into()])?;
        self.host
            .server(&run)
            .map(drop)
            .map_err(|why| Problem::new(Code::Failed, format!("The new version couldn't make its key: {why}")))
    }

    fn add_command(&self, record: &mut Installation) -> Result<Option<Note>, Problem> {
        let command = self.outside.commands.join(COMMAND);
        let doing = |error: &io::Error| failed("add the wordperch command", error);
        fs::create_dir_all(&self.outside.commands).map_err(|error| doing(&error))?;
        let program = self.place.manager_program();
        match fs::read_link(&command) {
            Ok(target) if target == program => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                record.command = Some(command.clone());
                self.save(record)?;
                std::os::unix::fs::symlink(&program, &command).map_err(|error| doing(&error))?;
            }
            _ => {
                return Ok(Some(note(
                    format!("{} already exists, so WordPerch left it alone.", command.display()),
                    Some(&format!("{} --folder {} status", program.display(), self.place.shown())),
                    true,
                )));
            }
        }
        record.command = Some(command);
        let found = std::env::var_os("PATH")
            .is_some_and(|paths| std::env::split_paths(&paths).any(|path| path == self.outside.commands));
        Ok((!found).then(|| {
            note(
                format!(
                    "Open a new terminal to use the wordperch command. If it isn't found, add {} to your PATH.",
                    self.outside.commands.display()
                ),
                None,
                false,
            )
        }))
    }
}

pub(crate) fn not_ready(why: &str) -> Problem {
    Problem::new(Code::ServerNotReady, format!("The server didn't become ready: {why}."))
}

pub(crate) fn private_root(root: &Path) -> io::Result<()> {
    if let Some(parent) = root.parent() {
        fs::create_dir_all(parent)?;
    }
    private_folder(root)
}
