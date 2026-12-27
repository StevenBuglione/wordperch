use std::fs::OpenOptions;
use std::io::{self, Read as _};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::Path;

use rustix::fs::OFlags;
use wordperch_manager_api::{Bundle, Code, Problem, Trust};
use wordperch_updates_api::{Asks, Change, Kind, LARGEST_REQUEST, Phase, REQUEST_FILE, Request};

use crate::files::{own_folder, remove_file};
use crate::operation::Asked;
use crate::told::fault;
use crate::update::Named;
use crate::{Host, Installer, REQUEST_WATCH, failed};

pub(crate) fn version_changed() -> Problem {
    Problem::new(
        Code::VersionChanged,
        "That isn't the version WordPerch can move to now.",
    )
}

fn refused(why: &str) -> Problem {
    Problem::new(
        Code::RequestRefused,
        format!("A request from the server was refused: {why}. Nothing changed."),
    )
}

fn read(path: &Path) -> Result<Vec<u8>, Problem> {
    let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits().cast_signed())
        .open(path)
        .map_err(|_| refused("it can't be opened as a plain file"))?;
    let found = file.metadata().map_err(|_| refused("it can't be looked at"))?;
    if !found.is_file() {
        return Err(refused("it isn't a plain file"));
    }
    if found.uid() != rustix::process::getuid().as_raw() {
        return Err(refused("it belongs to someone else"));
    }
    if found.len() > LARGEST_REQUEST {
        return Err(refused("it is too large"));
    }
    let mut text = Vec::new();
    file.take(LARGEST_REQUEST)
        .read_to_end(&mut text)
        .map_err(|_| refused("it can't be read"))?;
    Ok(text)
}

impl<H: Host> Installer<H> {
    pub(crate) fn hear_requests(&self) {
        drop(self.host.start(REQUEST_WATCH));
    }

    fn take_request(&self) -> Result<Option<Request>, Problem> {
        let folder = self.place.updates();
        let path = folder.join(REQUEST_FILE);
        match std::fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(failed("look at a request", &error)),
            Ok(_) => {}
        }
        if !own_folder(&folder) {
            return Err(refused("its folder isn't WordPerch's own"));
        }
        let text = read(&path);
        remove_file(&path).map_err(|error| failed("take a request", &error))?;
        let request = Request::read(&text?).ok_or_else(|| refused("it asks for something a server can't ask for"))?;
        Ok(Some(request))
    }

    pub fn answer_request(&self) -> Result<(), Problem> {
        self.installed()?;
        let Some(request) = self.take_request()? else {
            return Ok(());
        };
        let release = request.release.clone().unwrap_or_default();
        let kind = match request.asks {
            Asks::Look => {
                let looked = self.look_again(&self.installed()?);
                self.tell_all();
                return looked;
            }
            Asks::Update => Kind::Update,
            Asks::Back => Kind::Back,
        };
        let version = self.version_in_words(&release);
        let mut change = Change {
            request: Some(request.id.clone()),
            kind,
            version,
            phase: Phase::Preparing,
            percent: 2,
            automatic: request.automatic,
            at: crate::now(),
            problem: None,
            returned: 0,
        };
        self.tell(|state| state.change = Some(change.clone()));
        let Err(problem) = self.carry_out(&request, release) else {
            return Ok(());
        };
        let began = self
            .operation()?
            .and_then(|operation| operation.asked)
            .is_some_and(|asked| asked.request == request.id);
        if !began {
            change.phase = Phase::Refused;
            change.at = crate::now();
            change.problem = Some(fault(&problem));
            self.tell(|state| state.change = Some(change));
        }
        Err(problem)
    }

    fn carry_out(&self, request: &Request, release: String) -> Result<(), Problem> {
        let by = Asked {
            request: request.id.clone(),
            automatic: request.automatic,
        };
        let named = Named { release, by };
        if request.asks == Asks::Back {
            return self.roll_back_for(false, Some(named), &()).map(drop);
        }
        let record = self.installed()?;
        if request.automatic && record.failed.contains(&named.release) {
            return Err(Problem::new(
                Code::VersionSetAside,
                "That version isn't put on again by itself.",
            ));
        }
        self.look_again(&record)?;
        let found = self.named(&record, &named.release)?.ok_or_else(version_changed)?;
        let bundle = Bundle {
            file: self.bundle_at(&found.at, record.own_key.as_deref())?,
            trust: Trust::Signed,
            dry_run: false,
        };
        let updated = self.update_for(&bundle, Some(named), &()).map(drop);
        self.forget_downloads();
        updated
    }
}
