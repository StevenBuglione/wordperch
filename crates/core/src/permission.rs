#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    ReadLibrary,
    ReadOwn,
    ChangeOwn,
    ManageAccount,
    UsePlugins,
    Download,
    Upload,
    EditDetails,
    ShareBooks,
    UseAi,
    OpenAdministration,
    ManagePeople,
    ManageLibraries,
    ManageServer,
}

impl Permission {
    pub const ALL: [Self; 14] = [
        Self::ReadLibrary,
        Self::ReadOwn,
        Self::ChangeOwn,
        Self::ManageAccount,
        Self::UsePlugins,
        Self::Download,
        Self::Upload,
        Self::EditDetails,
        Self::ShareBooks,
        Self::UseAi,
        Self::OpenAdministration,
        Self::ManagePeople,
        Self::ManageLibraries,
        Self::ManageServer,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ReadLibrary => "ReadLibrary",
            Self::ReadOwn => "ReadOwn",
            Self::ChangeOwn => "ChangeOwn",
            Self::ManageAccount => "ManageAccount",
            Self::UsePlugins => "UsePlugins",
            Self::Download => "Download",
            Self::Upload => "Upload",
            Self::EditDetails => "EditDetails",
            Self::ShareBooks => "ShareBooks",
            Self::UseAi => "UseAi",
            Self::OpenAdministration => "OpenAdministration",
            Self::ManagePeople => "ManagePeople",
            Self::ManageLibraries => "ManageLibraries",
            Self::ManageServer => "ManageServer",
        }
    }

    #[must_use]
    pub const fn administers(self) -> bool {
        matches!(self, Self::ManagePeople | Self::ManageLibraries | Self::ManageServer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    LibraryRead,
    NotesRead,
    NotesWrite,
    ProgressRead,
    Admin,
}

impl Scope {
    pub const ALL: [Self; 5] = [
        Self::LibraryRead,
        Self::NotesRead,
        Self::NotesWrite,
        Self::ProgressRead,
        Self::Admin,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LibraryRead => "library:read",
            Self::NotesRead => "notes:read",
            Self::NotesWrite => "notes:write",
            Self::ProgressRead => "progress:read",
            Self::Admin => "admin",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.name() == name)
    }
}
