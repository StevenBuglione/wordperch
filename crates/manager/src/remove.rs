use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};
use std::path::{Component, Path, PathBuf};

use wordperch_address_api::{PROGRAM_SOCKET, VISITOR_SOCKET};
use wordperch_manager_api::{Code, Problem};

const SHOWN: usize = 20;

#[derive(Debug, Default)]
pub(crate) struct Found {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
    sockets: Vec<PathBuf>,
    pub(crate) bytes: u64,
    refused: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    owner: u32,
    device: u64,
}

impl Found {
    pub(crate) fn tree(&mut self, root: &Path, path: &Path, expected: Option<&BTreeSet<PathBuf>>) -> io::Result<()> {
        let bounds = Bounds {
            owner: rustix::process::getuid().as_raw(),
            device: fs::symlink_metadata(root)?.dev(),
        };
        let Some(steps) = steps_between(root, path) else {
            self.refuse(path, "is outside WordPerch's folder");
            return Ok(());
        };
        for step in steps {
            match fs::symlink_metadata(&step) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(error),
                Ok(found) if found.is_dir() => {}
                Ok(_) => {
                    self.refuse(&step, "isn't a folder");
                    return Ok(());
                }
            }
        }
        self.look(path, path, expected, bounds)
    }

    fn look(
        &mut self,
        top: &Path,
        path: &Path,
        expected: Option<&BTreeSet<PathBuf>>,
        bounds: Bounds,
    ) -> io::Result<()> {
        let found = fs::symlink_metadata(path)?;
        if found.uid() != bounds.owner {
            self.refuse(path, "belongs to someone else");
        } else if found.dev() != bounds.device {
            self.refuse(path, "is on another disk");
        } else if found.is_dir() {
            for entry in fs::read_dir(path)? {
                self.look(top, &entry?.path(), expected, bounds)?;
            }
            self.folders.push(path.to_owned());
        } else if self.sockets.iter().any(|ours| ours == path) {
            self.files.push(path.to_owned());
        } else if !found.is_file() {
            let link = found.file_type().is_symlink();
            self.refuse(path, if link { "is a link" } else { "isn't a plain file" });
        } else if expected.is_some_and(|names| path.strip_prefix(top).is_ok_and(|name| !names.contains(name))) {
            self.refuse(path, "wasn't made by WordPerch");
        } else {
            self.bytes = self.bytes.saturating_add(found.len());
            self.files.push(path.to_owned());
        }
        Ok(())
    }

    pub(crate) fn address(&mut self, root: &Path, folder: &Path) -> io::Result<()> {
        let own = rustix::process::getuid().as_raw();
        let sockets = [PROGRAM_SOCKET, VISITOR_SOCKET].map(|name| folder.join(name));
        let private = fs::symlink_metadata(folder).is_ok_and(|found| found.is_dir());
        let ours = |path: &PathBuf| {
            private && fs::symlink_metadata(path).is_ok_and(|found| found.file_type().is_socket() && found.uid() == own)
        };
        self.sockets.extend(sockets.into_iter().filter(ours));
        self.tree(root, folder, None)
    }

    pub(crate) fn file(&mut self, path: &Path) -> io::Result<()> {
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
            Ok(found) if found.is_file() && found.uid() == rustix::process::getuid().as_raw() => {
                self.files.push(path.to_owned());
            }
            Ok(_) => self.refuse(path, "isn't the file WordPerch made"),
        }
        Ok(())
    }

    pub(crate) fn link(&mut self, path: &Path, into: &Path) {
        match fs::read_link(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Ok(target) if absolute(path, &target).starts_with(into) => self.files.push(path.to_owned()),
            Ok(_) | Err(_) => self.refuse(path, "isn't the link WordPerch made"),
        }
    }

    pub(crate) fn known(&mut self, path: &Path, made: bool) {
        if !made {
            self.refuse(path, "wasn't made by WordPerch");
        }
    }

    pub(crate) fn folder(&mut self, path: &Path) {
        if fs::symlink_metadata(path).is_ok_and(|found| found.is_dir()) {
            self.folders.push(path.to_owned());
        }
    }

    pub(crate) fn refuse(&mut self, path: &Path, why: &str) {
        self.refused.push(format!("{} {why}", path.display()));
    }

    pub(crate) fn check(&self) -> Result<(), Problem> {
        if self.refused.is_empty() {
            return Ok(());
        }
        let count = self.refused.len();
        let mut problem = Problem::new(
            Code::UnexpectedFiles,
            format!(
                "Nothing was deleted. {count} unexpected: {}.",
                self.refused.first().map_or("", String::as_str)
            ),
        );
        problem.details.files = self.refused.iter().take(SHOWN).cloned().collect();
        Err(problem)
    }

    pub(crate) fn delete(self) -> Result<(), Problem> {
        self.check()?;
        for file in &self.files {
            crate::files::remove_file(file).map_err(|error| crate::failed("delete a file", &error))?;
        }
        for folder in &self.folders {
            fs::remove_dir(folder).map_err(|error| crate::failed("delete a folder", &error))?;
        }
        let gone = self.folders.last().or(self.files.last());
        gone.map_or(Ok(()), |path| reach_the_disk(path))
            .map_err(|error| crate::failed("make a deletion last", &error))
    }
}

fn reach_the_disk(gone: &Path) -> io::Result<()> {
    let left = gone.ancestors().skip(1).find_map(|folder| fs::File::open(folder).ok());
    left.map_or(Ok(()), |folder| Ok(rustix::fs::syncfs(folder)?))
}

fn absolute(link: &Path, target: &Path) -> PathBuf {
    link.parent().unwrap_or(link).join(target)
}

fn steps_between(root: &Path, path: &Path) -> Option<Vec<PathBuf>> {
    let inner = path.strip_prefix(root).ok()?;
    let mut at = root.to_owned();
    let mut steps = vec![at.clone()];
    for part in inner.components() {
        let Component::Normal(name) = part else {
            return None;
        };
        at.push(name);
        steps.push(at.clone());
    }
    (steps.len() > 1).then_some(steps)
}

pub(crate) fn tree(root: &Path, path: &Path) -> Result<(), Problem> {
    let mut found = Found::default();
    found
        .tree(root, path, None)
        .map_err(|error| crate::failed("look at what to delete", &error))?;
    found.delete()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn refusal(found: &Found) -> Vec<String> {
        found.check().unwrap_err().details.files.clone()
    }

    #[test]
    fn a_link_stops_the_whole_deletion_and_is_never_followed() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("wordperch");
        let outside = home.path().join("photos");
        fs::create_dir_all(root.join("data/state")).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("cat.jpg"), "cat").unwrap();
        fs::write(root.join("data/state/a"), "a").unwrap();
        symlink(&outside, root.join("data/more")).unwrap();
        let problem = tree(&root, &root.join("data")).unwrap_err();
        assert_eq!(problem.code, Code::UnexpectedFiles);
        assert!(problem.details.files[0].ends_with("is a link"));
        assert!(root.join("data/state/a").exists());
        assert!(outside.join("cat.jpg").exists());
    }

    #[test]
    fn a_folder_that_became_a_link_is_refused() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("wordperch");
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(home.path().join("photos/state")).unwrap();
        symlink(home.path().join("photos"), root.join("data")).unwrap();
        for path in ["data", "data/state"] {
            assert_eq!(tree(&root, &root.join(path)).unwrap_err().code, Code::UnexpectedFiles);
        }
        assert!(home.path().join("photos/state").exists());
    }

    #[test]
    fn nothing_outside_the_folder_or_the_folder_itself_is_deleted() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("wordperch");
        fs::create_dir(&root).unwrap();
        fs::create_dir(home.path().join("photos")).unwrap();
        for path in [
            home.path().join("photos"),
            root.join("../photos"),
            root.clone(),
            home.path().to_owned(),
        ] {
            assert_eq!(tree(&root, &path).unwrap_err().code, Code::UnexpectedFiles, "{path:?}");
        }
        assert!(home.path().join("photos").exists());
    }

    #[test]
    fn a_file_the_manifest_does_not_name_keeps_the_release() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path();
        fs::create_dir_all(root.join("releases/a/bin")).unwrap();
        fs::write(root.join("releases/a/bin/wordperch"), "x").unwrap();
        fs::write(root.join("releases/a/bin/mine"), "x").unwrap();
        let names = BTreeSet::from([PathBuf::from("bin/wordperch")]);
        let mut found = Found::default();
        found.tree(root, &root.join("releases/a"), Some(&names)).unwrap();
        assert_eq!(refusal(&found).len(), 1);
        found.delete().unwrap_err();
        assert!(root.join("releases/a/bin/wordperch").exists());
        fs::remove_file(root.join("releases/a/bin/mine")).unwrap();
        let mut found = Found::default();
        found.tree(root, &root.join("releases/a"), Some(&names)).unwrap();
        found.delete().unwrap();
        assert!(!root.join("releases/a").exists());
    }

    #[test]
    fn a_missing_folder_is_already_gone() {
        let home = tempfile::tempdir().unwrap();
        tree(home.path(), &home.path().join("work")).unwrap();
    }

    #[test]
    fn a_command_someone_else_made_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("wordperch");
        symlink("/usr/bin/true", home.path().join("command")).unwrap();
        let mut found = Found::default();
        found.link(&home.path().join("command"), &root);
        assert!(refusal(&found)[0].ends_with("isn't the link WordPerch made"));
    }

    #[test]
    fn another_disk_or_owner_is_refused() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join("data")).unwrap();
        fs::write(home.path().join("data/a"), "a").unwrap();
        let real = fs::symlink_metadata(home.path()).unwrap();
        for (owner, device, why) in [
            (real.uid() + 1, real.dev(), "belongs to someone else"),
            (real.uid(), real.dev() + 1, "is on another disk"),
        ] {
            let mut found = Found::default();
            let top = home.path().join("data");
            found.look(&top, &top, None, Bounds { owner, device }).unwrap();
            assert!(refusal(&found)[0].ends_with(why));
        }
    }
}
