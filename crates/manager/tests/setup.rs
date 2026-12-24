#![cfg(test)]

use workspace_hack as _;

mod common;

use std::cell::RefCell;
use std::fs;

use common::person::Act;
use common::{Home, build, unsigned};
use wordperch_manager_api::{
    Books, Code, Guide, Kind, Manager as _, Need, Part, PartState, Progress, Setup, SetupState, Shelves, Tailscale,
    Watch,
};

#[derive(Default)]
struct Guided {
    told: RefCell<Vec<Progress>>,
    needs: RefCell<Vec<Need>>,
    asked: RefCell<Vec<Shelves>>,
    answer: Option<Books>,
}

impl Watch for Guided {
    fn told(&self, progress: &Progress) {
        self.told.borrow_mut().push(progress.clone());
    }
}

impl Guide for Guided {
    fn needs(&self, need: &Need) {
        self.needs.borrow_mut().push(need.clone());
    }

    fn tailscale(&self) -> Option<Tailscale> {
        panic!("nothing to ask: this version makes no address")
    }

    fn books(&self, found: &Shelves) -> Option<Books> {
        self.asked.borrow_mut().push(found.clone());
        self.answer.clone()
    }
}

fn setup(home: &Home) -> Setup {
    Setup {
        bundle: Some(unsigned(&home.bundle(&build(1)))),
        look_in: Some(home.path("ada")),
        waits: true,
        watched: true,
        ..Setup::default()
    }
}

fn state_of(state: &SetupState, part: Part) -> PartState {
    state.parts.iter().find(|found| found.part == part).unwrap().state
}

fn novels(home: &Home) {
    fs::create_dir_all(home.path("ada/Novels")).unwrap();
    fs::write(home.path("ada/Novels/one.epub"), "x").unwrap();
}

#[test]
fn one_command_takes_a_clean_computer_to_a_server_someone_reads_on() {
    let home = Home::new();
    novels(&home);
    let guide = Guided {
        answer: Some(Books::Folder("/home/ada/Novels".into())),
        ..Guided::default()
    };
    home.person(&[(5, Act::Owns), (9, Act::MakesAccount)]);
    let request = Setup {
        address: Some("https://books.example.com/".to_owned()),
        ..setup(&home)
    };
    let state = home.manager().setup(&request, &guide).unwrap();
    assert!(state.finished && state.person.is_none(), "{state:?}");
    assert_eq!(state.address.as_deref(), Some("https://books.example.com/reader/"));
    assert!(
        state.parts.iter().all(|part| part.state == PartState::Done),
        "{state:?}"
    );
    let asked = guide.asked.borrow();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].folders[0].folder.ends_with("Novels"));
    assert_eq!(asked[0].kavita.as_deref(), Some("http://127.0.0.1:5000"));
    let needs = guide.needs.borrow();
    assert_eq!(needs.len(), 1, "one link is enough");
    assert!(needs[0].holds_code && needs[0].phone);
    assert_eq!(needs[0].link, "https://books.example.com/reader/#/setup?code=code-1");
    let told = guide.told.borrow();
    assert!(told.iter().all(|step| step.kind == Kind::Setup));
    assert!(
        told.windows(2).all(|pair| pair[0].percent <= pair[1].percent),
        "{told:?}"
    );
}

#[test]
fn running_it_again_does_only_what_is_left() {
    let home = Home::new();
    let first = Setup {
        waits: false,
        ..setup(&home)
    };
    let guide = Guided::default();
    let begun = home.manager().setup(&first, &guide).unwrap();
    assert!(!begun.finished);
    assert_eq!(state_of(&begun, Part::Owner), PartState::Waiting);
    assert_eq!(state_of(&begun, Part::Books), PartState::Waiting);
    assert_eq!(state_of(&begun, Part::Address), PartState::Later);
    assert!(begun.person.as_ref().is_some_and(|need| need.holds_code && !need.phone));
    assert!(begun.shelves.is_some());
    assert!(guide.needs.borrow().is_empty(), "the answer holds the link");

    home.person(&[(1, Act::Owns), (2, Act::MakesAccount), (3, Act::ChoosesBooks)]);
    let again = Setup {
        bundle: None,
        ..setup(&home)
    };
    assert!(home.manager().setup(&again, &Guided::default()).unwrap().finished);
    let installs = |home: &Home| {
        let commands = home.commands();
        commands.iter().filter(|command| command.ends_with("init-key")).count()
    };
    let (looks, stops) = (home.looks(), home.stops());
    let quiet = Guided::default();
    assert!(home.manager().setup(&setup(&home), &quiet).unwrap().finished);
    assert_eq!((home.looks(), home.stops(), installs(&home)), (looks, stops, 1));
    assert!(quiet.needs.borrow().is_empty() && quiet.asked.borrow().is_empty());
}

#[test]
fn an_agent_waits_without_ending_the_link_it_showed() {
    let home = Home::new();
    let gives = Setup {
        waits: false,
        watched: false,
        books: Some(Books::Later),
        ..setup(&home)
    };
    let shown = home.manager().setup(&gives, &()).unwrap().person.unwrap();
    assert!(shown.link.ends_with("code-1"));
    let waits = Setup {
        waits: true,
        bundle: None,
        ..gives
    };
    home.person(&[(100, Act::Owns), (120, Act::MakesAccount)]);
    let guide = Guided::default();
    let state = home.manager().setup(&waits, &guide).unwrap();
    assert!(state.finished);
    assert!(guide.needs.borrow().is_empty(), "the first link still works");
    let links = home
        .commands()
        .iter()
        .filter(|command| command.ends_with("admin link"))
        .count();
    assert_eq!(links, 1);
}

#[test]
fn a_link_nobody_used_is_replaced_when_it_stops_working() {
    let home = Home::new();
    let books = Some(Books::Later);
    let agent = Setup {
        watched: false,
        books: books.clone(),
        ..setup(&home)
    };
    let guide = Guided::default();
    let state = home.manager().setup(&agent, &guide).unwrap();
    assert!(!state.finished);
    assert!(guide.needs.borrow()[0].link.ends_with("code-1"));
    assert!(
        state.person.unwrap().link.ends_with("code-2"),
        "the answer has a link that works"
    );

    home.person(&[(500, Act::Owns), (510, Act::MakesAccount)]);
    let guide = Guided::default();
    let person = Setup { books, ..setup(&home) };
    assert!(home.manager().setup(&person, &guide).unwrap().finished);
    assert_eq!(guide.needs.borrow().len(), 2, "someone at the screen sees the new one");
}

#[test]
fn it_stops_waiting_after_an_hour() {
    let home = Home::new();
    let state = home.manager().setup(&setup(&home), &Guided::default()).unwrap();
    assert!(!state.finished && state.person.is_some());
    assert_eq!(home.looks(), 1800);
}

#[test]
fn a_dry_run_changes_nothing_and_says_what_it_would_do() {
    let home = Home::new();
    novels(&home);
    let plan = Setup {
        dry_run: true,
        address: Some("https://books.example.com".to_owned()),
        ..setup(&home)
    };
    let state = home.manager().setup(&plan, &()).unwrap();
    assert_eq!(state_of(&state, Part::Server), PartState::Planned);
    assert_eq!(state_of(&state, Part::Address), PartState::Planned);
    assert_eq!(state.shelves.unwrap().folders.len(), 1);
    assert!(!home.root().exists() && home.commands().is_empty());
}

#[test]
fn without_a_bundle_or_with_a_bad_answer_it_says_what_to_give_it() {
    let home = Home::new();
    let bare = Setup {
        bundle: None,
        ..setup(&home)
    };
    let problem = home.manager().setup(&bare, &()).unwrap_err();
    assert_eq!(problem.code, Code::NotInstalled);
    assert_eq!(problem.fix.as_deref(), Some("wordperch setup --file <bundle>"));
    let insecure = Setup {
        address: Some("https://ada:secret@books.example.com".to_owned()),
        ..setup(&home)
    };
    let problem = home.manager().setup(&insecure, &()).unwrap_err();
    assert_eq!(problem.code, Code::AddressRefused);
    assert!(!serde_json::to_string(&problem).unwrap().contains("secret"));
    assert!(!home.root().exists(), "a wrong answer is found before anything changes");
    let nowhere = Setup {
        books: Some(Books::Folder("/nothing".into())),
        ..setup(&home)
    };
    assert_eq!(
        home.manager().setup(&nowhere, &()).unwrap_err().code,
        Code::BooksRefused
    );
}

#[test]
fn an_address_that_stops_the_server_is_taken_back() {
    let home = Home::new();
    home.install(&build(1));
    let settings = home.root().join("settings.env");
    fs::write(&settings, "WORDPERCH_LOG=debug\n").unwrap();
    home.breaks(1);
    let request = Setup {
        address: Some("https://books.example.com".to_owned()),
        books: Some(Books::Later),
        ..setup(&home)
    };
    assert!(home.manager().setup(&request, &()).is_err());
    assert_eq!(fs::read_to_string(&settings).unwrap(), "WORDPERCH_LOG=debug\n");
}
