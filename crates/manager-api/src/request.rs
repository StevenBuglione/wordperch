use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trust {
    #[default]
    Signed,
    Unsigned,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bundle {
    pub file: PathBuf,
    pub trust: Trust,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Folder(PathBuf),
    Releases(String),
    ByHand,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wanted {
    pub from: Option<String>,
    pub version: Option<String>,
    pub key: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub bundle: Bundle,
    pub port: Option<u16>,
    pub key: Option<PathBuf>,
    pub start: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Takeover {
    pub bundle: Bundle,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Removal {
    pub delete_data: bool,
    pub confirmed: Option<String>,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Start {
    pub port: Option<u16>,
    pub dry_run: bool,
}
