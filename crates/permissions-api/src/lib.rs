use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;

pub use wordperch_core::permission::{Permission, Scope};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Role {
    #[default]
    Reader,
    Admin,
}

impl Role {
    pub const ALL: [Self; 2] = [Self::Reader, Self::Admin];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Reader => "reader",
            Self::Admin => "admin",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.name() == name)
    }
}

#[expect(clippy::struct_excessive_bools, reason = "one for each switch on a person's page")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Switches {
    pub download: bool,
    pub upload: bool,
    pub details: bool,
    pub ai: bool,
}

impl Switches {
    pub const ON: Self = Self {
        download: true,
        upload: true,
        details: true,
        ai: true,
    };
    pub const OFF: Self = Self {
        download: false,
        upload: false,
        details: false,
        ai: false,
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub role: Role,
    pub switches: Switches,
    pub libraries: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Through {
    App,
    Tv,
    ReadingApp,
    Agent,
    Key(Vec<Scope>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Administration {
    #[default]
    Closed,
    Confirmed,
    ServerCode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    pub person: Option<Person>,
    pub through: Through,
    pub administration: Administration,
}

impl SignedIn {
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.person.as_ref().map(|person| person.id.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of<'a> {
    Server,
    Person(&'a str),
    Library(&'a str),
}

#[derive(Debug, Clone, Copy)]
pub struct Ask<'a> {
    pub who: &'a SignedIn,
    pub permission: Permission,
    pub of: Of<'a>,
    pub scope: Option<Scope>,
}

impl<'a> Ask<'a> {
    #[must_use]
    pub fn own(who: &'a SignedIn, permission: Permission) -> Self {
        let of = match (permission, who.id()) {
            (Permission::ReadOwn | Permission::ChangeOwn | Permission::ManageAccount, Some(id)) => Of::Person(id),
            _ => Of::Server,
        };
        Self {
            who,
            permission,
            of,
            scope: None,
        }
    }

    #[must_use]
    pub const fn opened_to(self, scope: Option<Scope>) -> Self {
        Self { scope, ..self }
    }
}

pub trait Permissions {
    fn ready() -> Result<(), String>;
    fn allows(ask: &Ask<'_>) -> bool;
}
