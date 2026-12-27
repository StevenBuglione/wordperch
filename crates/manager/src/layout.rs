use std::path::{Component, Path, PathBuf};

pub const MANAGER_PROGRAM: &str = "libexec/wordperch/wordperch-manager";
pub const SERVER_PROGRAM: &str = "bin/wordperch";
pub const SERVICE: &str = "wordperch.service";
pub const UPDATER: &str = "wordperch-update.service";
pub const ADDRESS_PROGRAM: &str = "libexec/wordperch/wordperch-address";
pub const ADDRESS_SERVICE: &str = "wordperch-address.service";
pub const ADDRESS_WATCH: &str = "wordperch-address.path";
pub const REQUEST_SERVICE: &str = "wordperch-request.service";
pub const REQUEST_WATCH: &str = "wordperch-request.path";
pub const COMMAND: &str = "wordperch";
pub(crate) const UNPACKING: &str = ".unpacking";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    root: PathBuf,
}

impl Place {
    pub fn at(root: &Path) -> Option<Self> {
        let plain = root.is_absolute()
            && root
                .components()
                .all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
            && root.components().count() > 2
            && root.to_str().is_some_and(|text| !text.chars().any(char::is_control));
        plain.then(|| Self { root: root.to_owned() })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn shown(&self) -> String {
        self.root.display().to_string()
    }

    fn under(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn record(&self) -> PathBuf {
        self.under("installation.json")
    }

    pub fn operation(&self) -> PathBuf {
        self.under("operation.json")
    }

    pub fn lock(&self) -> PathBuf {
        self.under("lock")
    }

    pub fn settings(&self) -> PathBuf {
        self.under("settings.env")
    }

    pub fn current(&self) -> PathBuf {
        self.under("current")
    }

    pub fn releases(&self) -> PathBuf {
        self.under("releases")
    }

    pub fn release(&self, name: &str) -> PathBuf {
        self.releases().join(name)
    }

    pub fn managers(&self) -> PathBuf {
        self.under("manager")
    }

    pub fn current_manager(&self) -> PathBuf {
        self.managers().join("current")
    }

    pub fn manager_program(&self) -> PathBuf {
        self.current_manager().join("wordperch-manager")
    }

    pub fn data(&self) -> PathBuf {
        self.under("data")
    }

    pub fn state(&self) -> PathBuf {
        self.data().join("state")
    }

    pub fn assets(&self) -> PathBuf {
        self.data().join("assets")
    }

    pub fn plugins(&self) -> PathBuf {
        self.data().join("plugins")
    }

    pub fn key(&self) -> PathBuf {
        self.data().join("key.tink")
    }

    pub fn backups(&self) -> PathBuf {
        self.under("backups")
    }

    pub fn kept(&self) -> PathBuf {
        self.under("kept")
    }

    pub fn address(&self) -> PathBuf {
        self.under("address")
    }

    pub fn updates(&self) -> PathBuf {
        self.under("updates")
    }

    pub fn downloads(&self) -> PathBuf {
        self.under("downloads")
    }

    pub fn work(&self) -> PathBuf {
        self.under("work")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installation_never_takes_over_a_whole_disk_or_a_relative_path() {
        for path in ["/", "/home", "wordperch", "/home/ada/../bob", "/home/a\nb/x"] {
            assert!(Place::at(Path::new(path)).is_none(), "{path:?}");
        }
        assert!(Place::at(Path::new("/home/ada/.local/share/wordperch")).is_some());
    }
}
