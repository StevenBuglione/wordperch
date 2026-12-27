use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use wordperch_manager_api::{Change, Code, Note, Outcome, Problem, Release, Removal, Service};

use wordperch_updates_api::{AUTOMATIC_FILE, REQUEST_FILE, STATE_FILE};

use crate::bundle::{MANIFEST, SIGNATURE};
use crate::install::note;
use crate::layout::UNPACKING;
use crate::record::Installation;
use crate::remove::Found;
use crate::{
    ADDRESS_SERVICE, ADDRESS_WATCH, Host, Installer, MANAGER_PROGRAM, OLD_SERVICE, REQUEST_SERVICE, REQUEST_WATCH,
    SERVICE, UPDATER, failed,
};

impl<H: Host> Installer<H> {
    fn made_in(&self, release: &Release) -> Result<BTreeSet<PathBuf>, Problem> {
        let manifest = self.manifest(release)?;
        let own = [MANAGER_PROGRAM, MANIFEST, SIGNATURE].into_iter().map(PathBuf::from);
        Ok(manifest
            .files
            .iter()
            .map(|file| PathBuf::from(&file.path))
            .chain(own)
            .collect())
    }

    fn find_release(&self, found: &mut Found, release: &Release) -> Result<(), Problem> {
        let folder = self.place.release(&release.name);
        if fs::symlink_metadata(&folder).is_err() {
            return Ok(());
        }
        let made = self.made_in(release)?;
        found
            .tree(self.place.root(), &folder, Some(&made))
            .map_err(|error| failed("look at what to delete", &error))
    }

    pub(crate) fn remove_release(&self, release: &Release) -> Result<(), Problem> {
        let mut found = Found::default();
        self.find_release(&mut found, release)?;
        found.delete()
    }

    pub(crate) fn remove_everything(&self, removal: &Removal) -> Result<Change, Problem> {
        let Some(record) = self.record()? else {
            return self.nothing_installed(removal);
        };
        self.check_units()?;
        let lock = if removal.dry_run {
            None
        } else if self.unfinished()?.is_some() && !record.complete {
            return Err(self.busy());
        } else {
            Some(self.alone(&())?)
        };
        let record = self.record()?.unwrap_or(record);
        let programs = self.programs(&record)?;
        let data = self.data_found()?;
        programs.check()?;
        if removal.delete_data {
            data.check()?;
        }
        let release = self.current(&record).ok();
        let mut change = self.change(Outcome::Uninstalled, None);
        change.from.clone_from(&release);
        change.plan = self.removal_plan(&record, removal, data.bytes);
        if removal.dry_run {
            change.outcome = Outcome::Planned;
            return Ok(change);
        }
        if removal.delete_data {
            self.check_confirmed(removal, &change)?;
        }
        if removal.delete_data {
            change.notes.extend(self.sign_out());
        }
        self.stop_all()?;
        change.notes.extend(self.let_old_go(&record)?);
        self.remove_units()?;
        programs.delete()?;
        if removal.delete_data {
            self.data_found()?.delete()?;
        }
        drop(lock);
        for file in [self.place.operation(), self.place.lock(), self.place.record()] {
            crate::files::remove_file(&file).map_err(|error| failed("remove its records", &error))?;
        }
        if removal.delete_data {
            fs::remove_dir(self.place.root()).map_err(|error| failed("remove its folder", &error))?;
        } else {
            change.notes.push(note(
                format!(
                    "Your books and data are still in {}. Installing again uses them.",
                    self.place.shown()
                ),
                None,
                false,
            ));
        }
        change.notes.push(note(
            "AI sign-ins are in your own Podman storage and weren't touched.",
            Some("podman volume ls --filter name=wordperch"),
            false,
        ));
        Ok(change)
    }

    fn stop_all(&self) -> Result<(), Problem> {
        for unit in [ADDRESS_WATCH, ADDRESS_SERVICE, REQUEST_WATCH, REQUEST_SERVICE] {
            if self.host.state(unit) != Service::Missing {
                self.host.stop(unit)?;
            }
        }
        if self.host.state(SERVICE) != Service::Missing {
            self.host.stop(SERVICE)?;
            self.host.disable(SERVICE)?;
        }
        if self.host.state(UPDATER) != Service::Missing {
            self.host.stop(UPDATER)?;
        }
        Ok(())
    }

    fn let_old_go(&self, record: &Installation) -> Result<Option<Note>, Problem> {
        let Some(took) = &record.took_over else {
            return Ok(None);
        };
        self.unblock_old()?;
        let words = format!(
            "The server from before is still in {}, with its data from the day of the switch.",
            took.old.folder.display()
        );
        let command = format!("systemctl --user enable --now {OLD_SERVICE}");
        Ok(Some(note(words, Some(&command), true)))
    }

    fn nothing_installed(&self, removal: &Removal) -> Result<Change, Problem> {
        let mut change = self.change(Outcome::NothingInstalled, None);
        if self.place.data().exists() {
            change.notes.push(note(
                format!(
                    "There are books and data from an earlier installation in {}.",
                    self.place.shown()
                ),
                None,
                false,
            ));
            if removal.delete_data {
                return Err(self.not_installed().because(
                    "WordPerch deletes data only from an installation it has the records of. Delete that folder yourself, or install again first.",
                ));
            }
        }
        Ok(change)
    }

    fn programs(&self, record: &Installation) -> Result<Found, Problem> {
        let looking = |error: std::io::Error| failed("look at what to delete", &error);
        let root = self.place.root();
        let mut found = Found::default();
        for release in &record.releases {
            self.find_release(&mut found, release)?;
        }
        found
            .tree(root, &self.place.releases().join(UNPACKING), None)
            .map_err(looking)?;
        self.empty_after(&mut found, record)?;
        found.link(&self.place.current(), &self.place.releases());
        found.link(&self.place.current_manager(), &self.place.managers());
        if let Some(release) = &record.manager {
            found
                .tree(root, &self.place.managers().join(&release.name), None)
                .map_err(looking)?;
        }
        for folder in [self.place.work(), self.place.downloads()] {
            found.tree(root, &folder, None).map_err(looking)?;
        }
        if let Some(command) = &record.command {
            found.link(command, root);
        }
        found.folder(&self.place.releases());
        found.folder(&self.place.managers());
        Ok(found)
    }

    fn empty_after(&self, found: &mut Found, record: &Installation) -> Result<(), Problem> {
        let releases = record.releases.iter().map(|release| release.name.as_str());
        let managers = record.manager.iter().map(|release| release.name.as_str());
        for (folder, known) in [
            (
                self.place.releases(),
                releases.chain([UNPACKING]).collect::<BTreeSet<_>>(),
            ),
            (self.place.managers(), managers.chain(["current"]).collect()),
        ] {
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries {
                let entry = entry.map_err(|error| failed("look at what to delete", &error))?;
                let name = entry.file_name();
                found.known(&entry.path(), name.to_str().is_some_and(|name| known.contains(name)));
            }
        }
        Ok(())
    }

    fn data_found(&self) -> Result<Found, Problem> {
        let mut found = Found::default();
        for folder in [self.place.data(), self.place.backups(), self.place.kept()] {
            found
                .tree(self.place.root(), &folder, None)
                .map_err(|error| failed("look at what to delete", &error))?;
        }
        found
            .address(self.place.root(), &self.place.address())
            .map_err(|error| failed("look at what to delete", &error))?;
        let left = [REQUEST_FILE, STATE_FILE, AUTOMATIC_FILE]
            .into_iter()
            .map(PathBuf::from);
        let half = ["request.new", "automatic.new", "state.json.next"]
            .into_iter()
            .map(PathBuf::from);
        found
            .tree(
                self.place.root(),
                &self.place.updates(),
                Some(&left.chain(half).collect()),
            )
            .map_err(|error| failed("look at what to delete", &error))?;
        found
            .file(&self.place.settings())
            .map_err(|error| failed("look at what to delete", &error))?;
        Ok(found)
    }

    fn removal_plan(&self, record: &Installation, removal: &Removal, bytes: u64) -> Vec<String> {
        let mut plan = vec![
            "Stop the server and remove its services".to_owned(),
            format!("Delete the programs in {}", self.place.shown()),
        ];
        if let Some(command) = &record.command {
            plan.push(format!("Remove the wordperch command at {}", command.display()));
        }
        let data = format!(
            "books, data, sign-ins and backups in {} ({} MB)",
            self.place.shown(),
            bytes.div_ceil(1024 * 1024)
        );
        plan.push(if removal.delete_data {
            format!("Delete the {data}. This can't be undone")
        } else {
            format!("Keep the {data}")
        });
        plan
    }

    fn check_confirmed(&self, removal: &Removal, change: &Change) -> Result<(), Problem> {
        let name = self.confirmation();
        if removal.confirmed.as_deref() == Some(name.as_str()) {
            return Ok(());
        }
        let mut problem = Problem::new(
            Code::ConfirmationNeeded,
            format!(
                "Nothing was deleted. To delete everything in {}, confirm with its name, {name}.",
                self.place.shown()
            ),
        )
        .fixed_by(format!("wordperch uninstall --delete-data --confirm {name}"));
        problem.details.files.clone_from(&change.plan);
        Err(problem)
    }

    pub fn confirmation(&self) -> String {
        let name = self.place.root().file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_not_empty_stays() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join("releases")).unwrap();
        fs::write(home.path().join("releases/mine"), "x").unwrap();
        let mut found = Found::default();
        found.folder(&home.path().join("releases"));
        assert!(found.delete().is_err());
        assert!(home.path().join("releases/mine").exists());
    }
}
