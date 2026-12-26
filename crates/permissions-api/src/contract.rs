#![expect(clippy::panic, reason = "contract tests fail by panicking")]

use crate::{Administration, Ask, Of, Permission, Permissions, Person, Role, Scope, SignedIn, Switches, Through};

const ANN: &str = "ann";
const BOB: &str = "bob";

const READING: [Permission; 10] = [
    Permission::ReadLibrary,
    Permission::ReadOwn,
    Permission::ChangeOwn,
    Permission::ManageAccount,
    Permission::UsePlugins,
    Permission::Download,
    Permission::Upload,
    Permission::EditDetails,
    Permission::ShareBooks,
    Permission::UseAi,
];

const SWITCHED: [(Permission, Switches); 4] = [
    (
        Permission::Download,
        Switches {
            download: false,
            ..Switches::ON
        },
    ),
    (
        Permission::Upload,
        Switches {
            upload: false,
            ..Switches::ON
        },
    ),
    (
        Permission::EditDetails,
        Switches {
            details: false,
            ..Switches::ON
        },
    ),
    (
        Permission::UseAi,
        Switches {
            ai: false,
            ..Switches::ON
        },
    ),
];

const ADMINISTRATION: [Permission; 3] = [
    Permission::ManagePeople,
    Permission::ManageLibraries,
    Permission::ManageServer,
];

const TV: [Permission; 5] = [
    Permission::ReadLibrary,
    Permission::ReadOwn,
    Permission::ChangeOwn,
    Permission::UsePlugins,
    Permission::UseAi,
];

const EVERY_ADMINISTRATION: [Administration; 3] = [
    Administration::Closed,
    Administration::Confirmed,
    Administration::ServerCode,
];

fn ann(role: Role, switches: Switches) -> Person {
    Person {
        id: ANN.to_owned(),
        role,
        switches,
        libraries: None,
    }
}

fn someone(role: Role, through: Through, administration: Administration) -> SignedIn {
    SignedIn {
        person: Some(ann(role, Switches::ON)),
        through,
        administration,
    }
}

fn nobody(through: Through, administration: Administration) -> SignedIn {
    SignedIn {
        person: None,
        through,
        administration,
    }
}

fn check<T: Permissions>(who: &SignedIn, allowed: &[Permission]) {
    for permission in Permission::ALL {
        let answer = T::allows(&Ask::own(who, permission));
        assert_eq!(answer, allowed.contains(&permission), "{permission:?} for {who:?}");
    }
}

fn check_with_scope<T: Permissions>(who: &SignedIn, scope: Option<Scope>, allowed: &[Permission]) {
    for permission in Permission::ALL {
        let answer = T::allows(&Ask::own(who, permission).opened_to(scope));
        assert_eq!(
            answer,
            allowed.contains(&permission),
            "{permission:?} with {scope:?} for {who:?}"
        );
    }
}

pub fn the_policies_are_ready<T: Permissions>() {
    if let Err(problem) = T::ready() {
        panic!("{problem}");
    }
}

pub fn each_role_has_its_permissions<T: Permissions>() {
    let admin_closed: Vec<_> = READING.into_iter().chain([Permission::OpenAdministration]).collect();
    let admin_open: Vec<_> = Permission::ALL.to_vec();
    check::<T>(&someone(Role::Reader, Through::App, Administration::Closed), &READING);
    check::<T>(
        &someone(Role::Reader, Through::App, Administration::Confirmed),
        &READING,
    );
    check::<T>(
        &someone(Role::Admin, Through::App, Administration::Closed),
        &admin_closed,
    );
    check::<T>(
        &someone(Role::Admin, Through::App, Administration::Confirmed),
        &admin_open,
    );
}

pub fn the_servers_code_opens_the_server_and_takes_nothing_away<T: Permissions>() {
    let with_code: Vec<_> = READING.into_iter().chain(ADMINISTRATION).collect();
    check::<T>(
        &someone(Role::Reader, Through::App, Administration::ServerCode),
        &with_code,
    );
    check::<T>(
        &someone(Role::Admin, Through::App, Administration::ServerCode),
        &Permission::ALL,
    );
    let alone: Vec<_> = ADMINISTRATION.into_iter().chain([Permission::UsePlugins]).collect();
    check::<T>(&nobody(Through::App, Administration::ServerCode), &alone);
    check::<T>(&nobody(Through::App, Administration::Closed), &[]);
    check::<T>(&nobody(Through::App, Administration::Confirmed), &[]);
}

pub fn an_admin_keeps_everything_a_reader_has<T: Permissions>() {
    let throughs = [
        Through::App,
        Through::Tv,
        Through::ReadingApp,
        Through::Agent,
        Through::Key(vec![Scope::LibraryRead, Scope::NotesRead]),
    ];
    let switches = SWITCHED
        .into_iter()
        .map(|(_, s)| s)
        .chain([Switches::ON, Switches::OFF]);
    for switches in switches {
        for through in &throughs {
            let allowed = |role, administration, permission, scope| {
                let who = SignedIn {
                    person: Some(ann(role, switches)),
                    through: through.clone(),
                    administration,
                };
                T::allows(&Ask::own(&who, permission).opened_to(scope))
            };
            for (permission, scope, administration) in every_question() {
                let reader = allowed(Role::Reader, Administration::Closed, permission, scope);
                let admin = allowed(Role::Admin, administration, permission, scope);
                assert!(
                    admin || !reader,
                    "{permission:?} is lost by an admin through {through:?} with {administration:?}"
                );
            }
        }
    }
}

fn every_question() -> impl Iterator<Item = (Permission, Option<Scope>, Administration)> {
    Permission::ALL
        .into_iter()
        .flat_map(|permission| [None, Some(Scope::LibraryRead), Some(Scope::Admin)].map(|scope| (permission, scope)))
        .flat_map(|(permission, scope)| EVERY_ADMINISTRATION.map(|administration| (permission, scope, administration)))
}

pub fn a_switch_turns_off_one_thing_for_everyone<T: Permissions>() {
    for (switched, switches) in SWITCHED {
        for role in Role::ALL {
            let who = SignedIn {
                person: Some(ann(role, switches)),
                through: Through::App,
                administration: Administration::Confirmed,
            };
            let shares = role == Role::Admin || (switches.upload && switches.details);
            assert_eq!(
                T::allows(&Ask::own(&who, Permission::ShareBooks)),
                shares,
                "sharing for {who:?}"
            );
            for permission in READING.into_iter().filter(|p| *p != Permission::ShareBooks) {
                assert_eq!(
                    T::allows(&Ask::own(&who, permission)),
                    permission != switched,
                    "{permission:?} for {who:?}"
                );
            }
        }
    }
}

pub fn nobody_opens_what_belongs_to_someone_else<T: Permissions>() {
    for role in Role::ALL {
        for administration in EVERY_ADMINISTRATION {
            let who = someone(role, Through::App, administration);
            for permission in [Permission::ReadOwn, Permission::ChangeOwn, Permission::ManageAccount] {
                let of = |id| Ask {
                    of: Of::Person(id),
                    ..Ask::own(&who, permission)
                };
                assert!(T::allows(&of(ANN)), "{permission:?} of their own for {who:?}");
                assert!(!T::allows(&of(BOB)), "{permission:?} of another person for {who:?}");
                assert!(
                    !T::allows(&Ask {
                        of: Of::Server,
                        ..Ask::own(&who, permission)
                    }),
                    "{permission:?} without saying whose for {who:?}"
                );
            }
        }
    }
    let code = nobody(Through::App, Administration::ServerCode);
    for permission in [Permission::ReadOwn, Permission::ChangeOwn, Permission::ManageAccount] {
        assert!(!T::allows(&Ask {
            of: Of::Person(BOB),
            ..Ask::own(&code, permission)
        }));
    }
}

pub fn a_library_opens_to_the_people_it_was_given_to<T: Permissions>() {
    for role in Role::ALL {
        for administration in EVERY_ADMINISTRATION {
            let sees = |libraries: Option<&[&str]>, library| {
                let person = Person {
                    libraries: libraries.map(|ids| ids.iter().map(|&id| id.to_owned()).collect()),
                    ..ann(role, Switches::ON)
                };
                let who = SignedIn {
                    person: Some(person),
                    through: Through::App,
                    administration,
                };
                T::allows(&Ask {
                    of: Of::Library(library),
                    ..Ask::own(&who, Permission::ReadLibrary)
                })
            };
            assert!(sees(None, "comics"));
            assert!(sees(Some(&["novels", "comics"]), "comics"));
            assert!(!sees(Some(&["novels"]), "comics"), "{role:?} {administration:?}");
            assert!(!sees(Some(&[]), "comics"), "{role:?} {administration:?}");
        }
    }
}

pub fn a_tv_never_administers_or_changes_the_account<T: Permissions>() {
    for role in Role::ALL {
        for administration in EVERY_ADMINISTRATION {
            check::<T>(&someone(role, Through::Tv, administration), &TV);
        }
    }
}

pub fn programs_get_only_what_they_were_made_for<T: Permissions>() {
    for role in Role::ALL {
        for administration in EVERY_ADMINISTRATION {
            check::<T>(
                &someone(role, Through::ReadingApp, administration),
                &[Permission::ReadLibrary, Permission::Download],
            );
            check::<T>(&someone(role, Through::Agent, administration), &[Permission::UseAi]);
        }
    }
}

pub fn a_key_opens_only_its_scopes<T: Permissions>() {
    for role in Role::ALL {
        for administration in EVERY_ADMINISTRATION {
            let key = someone(role, Through::Key(vec![Scope::LibraryRead]), administration);
            let library = [Permission::ReadLibrary];
            check_with_scope::<T>(&key, Some(Scope::LibraryRead), &library);
            for scope in [
                None,
                Some(Scope::NotesRead),
                Some(Scope::NotesWrite),
                Some(Scope::Admin),
            ] {
                check_with_scope::<T>(&key, scope, &[]);
            }
            let notes = someone(role, Through::Key(vec![Scope::NotesRead]), administration);
            check_with_scope::<T>(&notes, Some(Scope::NotesRead), &[Permission::ReadOwn]);
            check_with_scope::<T>(&notes, Some(Scope::NotesWrite), &[]);
            let writes = someone(role, Through::Key(vec![Scope::NotesWrite]), administration);
            check_with_scope::<T>(&writes, Some(Scope::NotesWrite), &[Permission::ChangeOwn]);
            let progress = someone(role, Through::Key(vec![Scope::ProgressRead]), administration);
            check_with_scope::<T>(&progress, Some(Scope::ProgressRead), &[Permission::ReadOwn]);
            let never = someone(role, Through::Key(vec![Scope::Admin]), administration);
            check_with_scope::<T>(&never, Some(Scope::Admin), &[]);
        }
    }
    let server = nobody(Through::Key(vec![Scope::Admin]), Administration::Closed);
    check_with_scope::<T>(&server, Some(Scope::Admin), &ADMINISTRATION);
    for scope in [None, Some(Scope::LibraryRead), Some(Scope::NotesRead)] {
        check_with_scope::<T>(&server, scope, &[]);
    }
    let empty = nobody(Through::Key(Vec::new()), Administration::Closed);
    check_with_scope::<T>(&empty, Some(Scope::Admin), &[]);
}

#[macro_export]
macro_rules! permissions_contract {
    ($permissions:ty) => {
        $crate::permissions_contract!(@each $permissions:
            the_policies_are_ready
            each_role_has_its_permissions
            the_servers_code_opens_the_server_and_takes_nothing_away
            an_admin_keeps_everything_a_reader_has
            a_switch_turns_off_one_thing_for_everyone
            nobody_opens_what_belongs_to_someone_else
            a_library_opens_to_the_people_it_was_given_to
            a_tv_never_administers_or_changes_the_account
            programs_get_only_what_they_were_made_for
            a_key_opens_only_its_scopes
        );
    };
    (@each $permissions:ty: $($name:ident)+) => {
        $(
            #[test]
            fn $name() {
                $crate::contract::$name::<$permissions>();
            }
        )+
    };
}
