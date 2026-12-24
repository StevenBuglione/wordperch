use wordperch_core::db::Db;

pub const SNOOZE: i64 = 3 * 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    BackupFailed,
    BackupMissing,
    CopyFailed,
    CopyGone,
    DiskFull,
    LibrarySilent,
    ApprovalWaiting,
    PluginFailed,
    ServerUpdate,
    UpdateFailed,
    AddressTrouble,
    SignInEnds,
}

impl AlertKind {
    pub const ALL: [Self; 12] = [
        Self::BackupFailed,
        Self::BackupMissing,
        Self::CopyFailed,
        Self::CopyGone,
        Self::DiskFull,
        Self::LibrarySilent,
        Self::ApprovalWaiting,
        Self::PluginFailed,
        Self::ServerUpdate,
        Self::UpdateFailed,
        Self::AddressTrouble,
        Self::SignInEnds,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::BackupFailed => "backup_failed",
            Self::BackupMissing => "backup_missing",
            Self::CopyFailed => "copy_failed",
            Self::CopyGone => "copy_gone",
            Self::DiskFull => "disk_full",
            Self::LibrarySilent => "library_silent",
            Self::ApprovalWaiting => "approval_waiting",
            Self::PluginFailed => "plugin_failed",
            Self::ServerUpdate => "server_update",
            Self::UpdateFailed => "update_failed",
            Self::AddressTrouble => "address_trouble",
            Self::SignInEnds => "sign_in_ends",
        }
    }

    pub const fn action(self) -> Option<&'static str> {
        match self {
            Self::BackupFailed | Self::BackupMissing => Some("back_up"),
            Self::CopyFailed | Self::CopyGone | Self::DiskFull => Some("open_backups"),
            Self::LibrarySilent => Some("open_libraries"),
            Self::ApprovalWaiting | Self::PluginFailed => Some("open_plugins"),
            Self::ServerUpdate | Self::UpdateFailed => Some("open_update"),
            Self::AddressTrouble | Self::SignInEnds => Some("open_address"),
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub kind: AlertKind,
    pub subject: String,
    pub name: String,
    pub since: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Round {
    pub found: Vec<Finding>,
    pub unsure: Vec<(AlertKind, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownRelease {
    pub version: Option<String>,
    pub notes: Option<String>,
    pub checked_at: i64,
}

pub trait Alerts<D: Db> {
    fn settle(db: &D::Conn, round: &Round) -> Result<Vec<Finding>, D::Error>;
    fn standing(db: &D::Conn, now: i64) -> Result<Vec<Finding>, D::Error>;
    fn set_aside(db: &D::Conn, now: i64) -> Result<Vec<Finding>, D::Error>;
    fn snooze(db: &D::Conn, kind: AlertKind, subject: &str, until: i64) -> Result<bool, D::Error>;
    fn failed_backup(db: &D::Conn) -> Result<Option<i64>, D::Error>;
    fn finished_backup(db: &D::Conn) -> Result<Option<i64>, D::Error>;
    fn tried_nightly(db: &D::Conn) -> Result<Option<i64>, D::Error>;
    fn release(db: &D::Conn) -> Result<Option<KnownRelease>, D::Error>;
    fn keep_release(db: &D::Conn, release: &KnownRelease) -> Result<(), D::Error>;
}
