#![cfg(test)]

use workspace_hack as _;

mod common;

use std::cell::{Cell, RefCell};
use std::fs;
use std::os::unix::net::UnixListener;

use common::person::Act;
use common::tailnet::{Next, ORIGIN, SIGN_IN};
use common::{Home, build, unsigned};
use wordperch_address_api::{Phase, Reach, Trouble};
use wordperch_manager_api::{
    Books, Check, Code, Condition, Finding, Guide, Kind, Manager as _, Need, Note, Part, PartState, Progress, Removal,
    Setup, SetupState, Shelves, Tailscale, Watch,
};

#[derive(Default)]
struct Person {
    answer: Option<Tailscale>,
    asked: Cell<u32>,
    told: RefCell<Vec<Progress>>,
    needs: RefCell<Vec<Need>>,
}

impl Watch for Person {
    fn told(&self, progress: &Progress) {
        self.told.borrow_mut().push(progress.clone());
    }
}

impl Guide for Person {
    fn needs(&self, need: &Need) {
        self.needs.borrow_mut().push(need.clone());
    }

    fn tailscale(&self) -> Option<Tailscale> {
        self.asked.set(self.asked.get() + 1);
        self.answer
    }

    fn books(&self, _: &Shelves) -> Option<Books> {
        None
    }
}

fn who(answer: Tailscale) -> Person {
    Person {
        answer: Some(answer),
        ..Person::default()
    }
}

fn setup(home: &Home) -> Setup {
    Setup {
        bundle: Some(unsigned(&home.bundle(&build(1)))),
        books: Some(Books::Later),
        waits: true,
        watched: true,
        ..Setup::default()
    }
}

fn state_of(state: &SetupState, part: Part) -> PartState {
    state.parts.iter().find(|found| found.part == part).unwrap().state
}

fn address_of(home: &Home) -> Finding {
    let mut findings = home.manager().doctor(false).unwrap().findings;
    findings.retain(|found| found.check == Check::Address);
    assert_eq!(findings.len(), 1, "{findings:?}");
    findings.remove(0)
}

fn steps() -> Vec<(u32, Next)> {
    vec![
        (1, Next::Is(Phase::SignIn)),
        (4, Next::Is(Phase::Approve)),
        (6, Next::Is(Phase::Certificate)),
        (8, Next::Is(Phase::Checking)),
        (9, Next::Is(Phase::Ready)),
    ]
}

fn secured() -> Home {
    let home = Home::with_tailscale();
    home.tailscale(&steps());
    home.person(&[(20, Act::Owns), (21, Act::MakesAccount)]);
    let state = home.manager().setup(&setup(&home), &who(Tailscale::MyDevices)).unwrap();
    assert!(state.finished, "{state:?}");
    home
}

#[test]
fn one_answer_and_one_sign_in_give_the_server_an_address_before_the_account_is_made() {
    let home = Home::with_tailscale();
    home.tailscale(&steps());
    home.person(&[(20, Act::Owns), (21, Act::MakesAccount)]);
    let person = who(Tailscale::MyDevices);
    let state = home.manager().setup(&setup(&home), &person).unwrap();
    assert!(
        state.finished
            && state
                .notes
                .iter()
                .all(|note| note.fix.as_deref() != Some("wordperch setup"))
    );
    assert_eq!(state.address, Some(format!("{ORIGIN}/reader/")));
    assert_eq!(state_of(&state, Part::Address), PartState::Done);
    assert_eq!(person.asked.get(), 1);
    assert_eq!(home.turns(), [Some(Reach::Private)]);
    assert!(home.holds_address());
    let needs = person.needs.borrow();
    let links: Vec<&str> = needs.iter().map(|need| need.link.as_str()).collect();
    assert_eq!(links[0], SIGN_IN);
    assert!(links[1].starts_with("https://login.tailscale.com/f/serve"));
    assert!(
        links[2].starts_with(&format!("{ORIGIN}/reader/#/setup?code=")),
        "{links:?}"
    );
    assert!(needs[2].phone && needs[2].reason.contains("Tailscale app"), "{needs:?}");
    let told = person.told.borrow();
    assert!(told.iter().all(|step| step.kind == Kind::Setup));
    assert!(
        told.windows(2).all(|pair| pair[0].percent <= pair[1].percent),
        "one bar that only grows: {told:?}"
    );
    let words: Vec<&str> = told.iter().map(|step| step.message.as_str()).collect();
    assert!(words.contains(&"Waiting for you to sign in to Tailscale"), "{words:?}");

    let quiet = Person::default();
    assert!(home.manager().setup(&setup(&home), &quiet).unwrap().finished);
    assert_eq!(
        (quiet.asked.get(), home.turns().len()),
        (0, 1),
        "nothing is asked twice"
    );
}

#[test]
fn with_family_no_phone_needs_the_tailscale_app() {
    let home = Home::with_tailscale();
    home.tailscale(&[
        (1, Next::Is(Phase::SignIn)),
        (2, Next::Is(Phase::ApprovePublic)),
        (3, Next::Is(Phase::Ready)),
    ]);
    home.person(&[(20, Act::Owns), (21, Act::MakesAccount)]);
    let person = who(Tailscale::Family);
    assert!(home.manager().setup(&setup(&home), &person).unwrap().finished);
    assert_eq!(home.turns(), [Some(Reach::Public)]);
    let needs = person.needs.borrow();
    assert!(needs[1].reason.contains("public address"));
    assert!(!needs[2].reason.contains("Tailscale app"), "{needs:?}");
}

#[test]
fn an_agent_gets_each_link_as_its_answer_and_goes_on_from_there() {
    let home = Home::with_tailscale();
    home.tailscale(&steps());
    let agent = Setup {
        tailscale: Some(Tailscale::MyDevices),
        waits: false,
        watched: false,
        ..setup(&home)
    };
    let first = home.manager().setup(&agent, &()).unwrap();
    let need = first.person.as_ref().unwrap();
    assert!(!first.finished && !need.holds_code);
    assert_eq!(
        (need.link.as_str(), state_of(&first, Part::Address)),
        (SIGN_IN, PartState::Waiting)
    );
    let again = home.manager().setup(&agent, &()).unwrap();
    assert_eq!(again.person.unwrap().link, SIGN_IN);
    assert_eq!(home.turns().len(), 1, "asking again doesn't begin again");
    home.tailscale(&[(1, Next::Is(Phase::Ready))]);
    home.manager().stop(false).unwrap();
    home.manager().start(wordperch_manager_api::Start::default()).unwrap();
    let last = home
        .manager()
        .setup(
            &Setup {
                waits: true,
                ..agent.clone()
            },
            &(),
        )
        .unwrap();
    assert!(last.person.unwrap().link.starts_with(ORIGIN));
}

#[test]
fn books_given_with_the_address_are_connected_before_the_sign_in() {
    let home = Home::with_tailscale();
    home.tailscale(&steps());
    let folder = home.path("Novels");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("lantern.epub"), "a book").unwrap();
    let agent = Setup {
        tailscale: Some(Tailscale::MyDevices),
        books: Some(Books::Folder(folder)),
        waits: false,
        watched: false,
        ..setup(&home)
    };
    let first = home.manager().setup(&agent, &()).unwrap();
    assert_eq!(first.person.as_ref().unwrap().link, SIGN_IN);
    assert_eq!(state_of(&first, Part::Books), PartState::Done, "{first:?}");
    let next = Setup { books: None, ..agent };
    let again = home.manager().setup(&next, &()).unwrap();
    assert_eq!(state_of(&again, Part::Books), PartState::Done, "{again:?}");
}

#[test]
fn an_agent_that_was_told_nothing_is_never_asked_and_chooses_nothing() {
    let home = Home::with_tailscale();
    let agent = Setup {
        waits: false,
        watched: false,
        ..setup(&home)
    };
    let state = home.manager().setup(&agent, &()).unwrap();
    assert_eq!(state_of(&state, Part::Address), PartState::Later);
    assert!(home.turns().is_empty() && !home.holds_address());
}

#[test]
fn when_tailscale_is_down_setup_goes_on_with_the_local_address() {
    let home = Home::with_tailscale();
    home.tailscale(&[(20, Next::Fails(Trouble::ServiceUnreachable))]);
    home.person(&[(30, Act::Owns), (31, Act::MakesAccount)]);
    let person = who(Tailscale::MyDevices);
    let state = home.manager().setup(&setup(&home), &person).unwrap();
    assert!(state.finished, "{state:?}");
    assert!(
        state
            .address
            .as_deref()
            .is_some_and(|address| address.starts_with("http://127.0.0.1"))
    );
    assert_eq!(state_of(&state, Part::Address), PartState::Later);
    assert!(
        state
            .notes
            .iter()
            .any(|note| note.message.contains("Tailscale doesn't answer")
                && note.message.contains("works on this computer")),
        "{state:?}"
    );
    home.running();
}

#[test]
fn an_address_someone_set_up_is_kept_and_nothing_is_asked() {
    let home = Home::with_tailscale();
    home.install(&build(1));
    fs::write(
        home.root().join("settings.env"),
        "WORDPERCH_PUBLIC_ORIGIN=https://books.example.com\n",
    )
    .unwrap();
    home.has_an_owner();
    home.person(&[(1, Act::MakesAccount)]);
    let person = who(Tailscale::Family);
    let state = home.manager().setup(&setup(&home), &person).unwrap();
    assert_eq!(state.address.as_deref(), Some("https://books.example.com/reader/"));
    assert_eq!(person.asked.get(), 0);
    let asks = Setup {
        tailscale: Some(Tailscale::Family),
        ..setup(&home)
    };
    let problem = home.manager().setup(&asks, &person).unwrap_err();
    assert_eq!(problem.code, Code::AddressExists);
    assert!(home.turns().is_empty() && !home.holds_address());
}

#[test]
fn a_version_without_the_program_says_so_only_when_asked_for_it() {
    let home = Home::new();
    let asks = Setup {
        tailscale: Some(Tailscale::MyDevices),
        ..setup(&home)
    };
    let problem = home.manager().setup(&asks, &()).unwrap_err();
    assert_eq!(problem.code, Code::AddressNotOffered);
    assert_eq!(
        home.manager().holding_address().unwrap_err().code,
        Code::AddressNotOffered
    );
}

#[test]
fn signing_in_again_is_the_same_command_before_and_after_it_ended() {
    let home = secured();
    home.sign_in_ends(i64::MAX);
    assert_eq!(address_of(&home).condition, Condition::Good);
    home.sign_in_ends(now() + 3 * 86_400 + 60);
    let ending = address_of(&home);
    assert_eq!(ending.condition, Condition::Notice);
    assert!(ending.message.contains("in 3 days"), "{ending:?}");
    assert_eq!(ending.problem.unwrap().fix.as_deref(), Some("wordperch setup"));
    for ended in [false, true] {
        if ended {
            home.tailscale(&[(1, Next::Fails(Trouble::SignInEnded))]);
            home.pauses();
            assert_eq!(address_of(&home).problem.unwrap().code, Code::TailscaleSignInEnded);
            let notes = home.manager().status().unwrap().notes;
            assert!(
                notes.iter().any(|note| note.fix.as_deref() == Some("wordperch setup")),
                "{notes:?}"
            );
        }
        let turns = home.turns().len();
        home.tailscale(&[(1, Next::Is(Phase::SignIn)), (3, Next::Is(Phase::Ready))]);
        let person = Person::default();
        assert!(home.manager().setup(&setup(&home), &person).unwrap().finished);
        assert_eq!(person.needs.borrow()[0].link, SIGN_IN);
        assert_eq!((person.asked.get(), home.turns().len()), (0, turns + 1));
    }
}

#[test]
fn a_program_that_stopped_is_started_again_by_the_doctor() {
    let home = secured();
    home.holder_dies();
    let before = address_of(&home);
    assert_eq!(before.problem.unwrap().code, Code::AddressMakerStopped);
    drop(home.manager().doctor(true).unwrap());
    assert!(home.holds_address());
}

#[test]
fn an_update_keeps_the_address_and_never_uses_it_in_the_trial() {
    let home = secured();
    let bundle = unsigned(&home.bundle(&build(2)));
    fs::write(home.path("units/wordperch-address.path"), stale(&home)).unwrap();
    home.manager().update(&bundle, &()).unwrap();
    assert_eq!(home.running(), 2);
    assert_eq!(
        home.manager().status().unwrap().address,
        Some(format!("{ORIGIN}/reader/"))
    );
    let watch = fs::read_to_string(home.path("units/wordperch-address.path")).unwrap();
    assert!(watch.contains("PathExists="), "the new manager writes its own services");
}

fn stale(home: &Home) -> String {
    let text = fs::read_to_string(home.path("units/wordperch-address.path")).unwrap();
    text.lines().next().unwrap().to_owned()
}

#[test]
fn the_program_gets_only_its_folder_and_the_certificates() {
    let home = secured();
    let run = home.manager().holding_address().unwrap();
    assert!(run.apart && run.args.is_empty());
    let names: Vec<&str> = run.environment.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["WORDPERCH_ADDRESS_DIR", "SSL_CERT_FILE"]);
    let service = fs::read_to_string(home.path("units/wordperch-address.service")).unwrap();
    for line in [
        "PartOf=wordperch.service",
        "NoNewPrivileges=true",
        "SystemCallFilter=@system-service",
    ] {
        assert!(service.contains(line), "{line}");
    }
}

#[test]
fn turning_it_off_and_uninstalling_leave_nothing_behind() {
    let home = secured();
    let off = Setup {
        tailscale: Some(Tailscale::Off),
        ..setup(&home)
    };
    let state = home.manager().setup(&off, &()).unwrap();
    assert!(state.address.unwrap().starts_with("http://"));
    assert!(!home.holds_address());
    let points = |notes: &[Note]| {
        notes
            .iter()
            .any(|note| note.message.contains("https://login.tailscale.com/admin/machines"))
    };
    assert!(points(&state.notes), "{:?}", state.notes);
    let again = home.manager().setup(&off, &()).unwrap();
    assert!(!points(&again.notes), "it was off already");

    home.tailscale(&[(1, Next::Is(Phase::Ready))]);
    let on = Setup {
        tailscale: Some(Tailscale::MyDevices),
        ..setup(&home)
    };
    home.manager().setup(&on, &()).unwrap();
    let folder = home.root().join("address");
    let _socket = UnixListener::bind(folder.join("program.sock")).unwrap();
    let keeps = home.manager().uninstall(&Removal::default()).unwrap();
    assert!(folder.join("address.json").exists(), "{keeps:?}");
    assert_eq!(
        home.turns().last(),
        Some(&Some(Reach::Private)),
        "the sign-in stays with the data"
    );

    home.manager().setup(&setup(&home), &()).unwrap();
    let gone = Removal {
        delete_data: true,
        confirmed: Some("wordperch".to_owned()),
        dry_run: false,
    };
    let change = home.manager().uninstall(&gone).unwrap();
    assert!(points(&change.notes), "{:?}", change.notes);
    assert_eq!(home.turns().last(), Some(&None), "it signs out first");
    assert!(!home.root().exists());
}

#[test]
fn an_unknown_socket_in_the_address_folder_stops_the_deletion() {
    let home = secured();
    let _socket = UnixListener::bind(home.root().join("address/mine.sock")).unwrap();
    let gone = Removal {
        delete_data: true,
        confirmed: Some("wordperch".to_owned()),
        dry_run: false,
    };
    let problem = home.manager().uninstall(&gone).unwrap_err();
    assert_eq!(problem.code, Code::UnexpectedFiles);
    assert!(home.root().join("data/key.tink").exists());
    assert!(home.holds_address(), "nothing was stopped or signed out");
}

fn now() -> i64 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    i64::try_from(since.as_secs()).unwrap()
}
