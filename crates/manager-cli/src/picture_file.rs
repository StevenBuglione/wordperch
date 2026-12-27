use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wordperch_manager::host;

use crate::picture::Picture;

const WITHOUT_AN_END: Duration = Duration::from_hours(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Setup,
    Agent,
}

impl Purpose {
    const fn name(self) -> &'static str {
        match self {
            Self::Setup => "setup",
            Self::Agent => "agent",
        }
    }

    pub(crate) fn keep(self, picture: &Picture, expires_at: Option<i64>) -> Option<String> {
        let folder = folder()?;
        self.forget_in(&folder);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        self.keep_in(&folder, &picture.png()?, now, expires_at, host::removes_later)
    }

    pub(crate) fn forget(self) {
        if let Some(folder) = folder() {
            self.forget_in(&folder);
        }
    }

    fn keep_in(
        self,
        folder: &Path,
        bytes: &[u8],
        now: Duration,
        expires_at: Option<i64>,
        removes_later: impl FnOnce(&Path, Duration) -> bool,
    ) -> Option<String> {
        let left = match expires_at {
            Some(end) => Duration::from_secs(u64::try_from(end).ok()?).checked_sub(now)?,
            None => WITHOUT_AN_END,
        };
        let file = folder.join(format!("{}-{}.png", self.name(), now.as_nanos()));
        let shown = file.to_str()?.to_owned();
        if !removes_later(&file, left) {
            return None;
        }
        write(folder, &file, bytes).ok().map(|()| shown)
    }

    fn forget_in(self, folder: &Path) {
        let mine = |path: &PathBuf| {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            name.strip_suffix(".png")
                .and_then(|name| name.split_once('-'))
                .is_some_and(|(purpose, _)| purpose == self.name())
        };
        for file in fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(mine)
        {
            drop(fs::remove_file(file));
        }
    }
}

fn folder() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute() && folder.is_dir())
        .map(|folder| folder.join("wordperch"))
}

fn write(folder: &Path, file: &Path, bytes: &[u8]) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)?
        .write_all(bytes)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    const NOW: Duration = Duration::from_secs(1000);

    #[test]
    fn only_its_person_reads_the_file_and_it_goes_when_the_link_does() {
        let outside = tempfile::tempdir().unwrap();
        let folder = outside.path().join("wordperch");
        let mut planned = None;
        let kept = Purpose::Setup.keep_in(&folder, b"code", NOW, Some(1900), |file, left| {
            planned = Some((file.to_owned(), left));
            true
        });
        let file = PathBuf::from(kept.unwrap());
        assert_eq!(planned, Some((file.clone(), Duration::from_mins(15))));
        assert_eq!(fs::read(&file).unwrap(), b"code");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&folder), mode(&file)), (0o700, 0o600));
    }

    #[test]
    fn there_is_no_file_when_nothing_would_remove_it_or_the_link_is_over() {
        let outside = tempfile::tempdir().unwrap();
        let folder = outside.path().join("wordperch");
        let keep = |end, removes| Purpose::Setup.keep_in(&folder, b"code", NOW, end, |_, _| removes);
        assert_eq!(keep(Some(1900), false), None);
        assert_eq!(keep(Some(999), true), None);
        assert!(!folder.exists());
        assert!(keep(None, true).is_some());
    }

    #[test]
    fn forgetting_one_kind_leaves_the_other() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["setup-1.png", "setup-2.png", "agent-1.png", "setup.txt"] {
            fs::write(folder.path().join(name), "x").unwrap();
        }
        Purpose::Setup.forget_in(folder.path());
        let mut left: Vec<_> = fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["agent-1.png", "setup.txt"]);
    }
}
