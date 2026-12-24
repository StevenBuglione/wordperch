use wordperch_permissions_api::{Administration, Ask, Of, Permission, Person, Role, Scope, Switches, Through};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Situation {
    pub(super) person: Option<(Role, Switches)>,
    pub(super) means: Means,
    pub(super) administration: Administration,
    pub(super) permission: Permission,
    pub(super) scope: Option<Scope>,
    pub(super) whose: Whose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Means {
    App,
    Tv,
    ReadingApp,
    Agent,
    Key([bool; Scope::ALL.len()]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Whose {
    Server,
    Mine,
    Theirs,
    EveryLibrary,
    GivenLibrary,
    OtherLibrary,
}

impl Means {
    fn of(through: &Through) -> Self {
        match through {
            Through::App => Self::App,
            Through::Tv => Self::Tv,
            Through::ReadingApp => Self::ReadingApp,
            Through::Agent => Self::Agent,
            Through::Key(scopes) => Self::Key(Scope::ALL.map(|scope| scopes.contains(&scope))),
        }
    }

    pub(super) fn scopes(self) -> impl Iterator<Item = Scope> {
        let held = match self {
            Self::Key(held) => held,
            Self::App | Self::Tv | Self::ReadingApp | Self::Agent => [false; Scope::ALL.len()],
        };
        Scope::ALL
            .into_iter()
            .zip(held)
            .filter_map(|(scope, held)| held.then_some(scope))
    }
}

impl Whose {
    fn of(of: Of<'_>, person: Option<&Person>) -> Self {
        match of {
            Of::Server => Self::Server,
            Of::Person(id) if person.is_some_and(|person| person.id == id) => Self::Mine,
            Of::Person(_) => Self::Theirs,
            Of::Library(id) => match person.map(|person| &person.libraries) {
                Some(None) => Self::EveryLibrary,
                Some(Some(given)) if given.iter().any(|library| library == id) => Self::GivenLibrary,
                Some(Some(_)) | None => Self::OtherLibrary,
            },
        }
    }
}

impl Situation {
    pub(super) fn of(ask: &Ask<'_>) -> Self {
        let person = ask.who.person.as_ref();
        Self {
            person: person.map(|person| (person.role, person.switches)),
            means: Means::of(&ask.who.through),
            administration: ask.who.administration,
            permission: ask.permission,
            scope: ask.scope,
            whose: Whose::of(ask.of, person),
        }
    }
}
