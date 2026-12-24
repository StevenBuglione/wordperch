use std::collections::HashSet;
use std::io::{ErrorKind, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use wordperch_library_api::people::{Picture, PortraitFiles, Size};

const SMALL: &str = ".small.jpg";
const LARGE: &str = ".large.jpg";

#[derive(Debug, Clone)]
pub struct Portraits {
    dir: PathBuf,
}

impl Portraits {
    fn file(&self, version: &str, size: Size) -> Option<PathBuf> {
        let named = !version.is_empty() && version.bytes().all(|b| b.is_ascii_hexdigit());
        let ending = match size {
            Size::Small => SMALL,
            Size::Large => LARGE,
        };
        named.then(|| self.dir.join(format!("{version}{ending}")))
    }

    fn write(&self, version: &str, size: Size, bytes: &[u8]) -> std::io::Result<()> {
        let target = self
            .file(version, size)
            .ok_or_else(|| std::io::Error::from(ErrorKind::InvalidInput))?;
        let mut random = [0_u8; 8];
        getrandom::fill(&mut random).map_err(std::io::Error::other)?;
        let part = self.dir.join(format!(".portrait-{}.part", u64::from_le_bytes(random)));
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&part)
            .and_then(|mut file| file.write_all(bytes))
            .and_then(|()| std::fs::rename(&part, target));
        if written.is_err() {
            drop(std::fs::remove_file(&part));
        }
        written
    }
}

impl PortraitFiles for Portraits {
    fn new(assets: &Path) -> Self {
        Self {
            dir: assets.join("portraits"),
        }
    }

    fn has(&self, version: &str) -> bool {
        [Size::Small, Size::Large]
            .into_iter()
            .all(|size| self.file(version, size).is_some_and(|file| file.is_file()))
    }

    fn keep(&self, picture: &Picture) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        self.write(&picture.version, Size::Small, &picture.small)?;
        self.write(&picture.version, Size::Large, &picture.large)
    }

    fn read(&self, version: &str, size: Size) -> std::io::Result<Option<Vec<u8>>> {
        let Some(file) = self.file(version, size) else {
            return Ok(None);
        };
        match std::fs::read(file) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn keep_only(&self, versions: &[String]) -> std::io::Result<()> {
        let wanted: HashSet<&str> = versions.iter().map(String::as_str).collect();
        let entries = match std::fs::read_dir(&self.dir) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            entries => entries?,
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let version = name
                .to_str()
                .and_then(|name| name.strip_suffix(SMALL).or_else(|| name.strip_suffix(LARGE)));
            if version.is_some_and(|version| !wanted.contains(version)) {
                std::fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }
}
