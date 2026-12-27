#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::path::PathBuf;

use common::page::Page;
use common::{Build, Fault, Home, build, signed};
use wordperch_manager::REQUEST_SERVICE;
use wordperch_manager::releases::Blocked;
use wordperch_manager_api::{
    Bundle, Change, Code, Install, Manager as _, Outcome, Problem, Removal, Source, Step, Wanted,
};
use wordperch_updates_api::Asks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum From {
    File,
    Page,
}

const BOTH: [From; 2] = [From::File, From::Page];

struct Server {
    home: Home,
    page: Page,
    from: From,
}

fn withdrawn(build: u32) -> Vec<Blocked> {
    vec![Blocked {
        version: "0.1.0".to_owned(),
        build: Some(build),
        why: "It loses the place in long books.".to_owned(),
    }]
}

fn file_of(build: u32) -> String {
    format!("/v0.1.0/signed-{build}.tar")
}

impl Server {
    fn new(from: From) -> Self {
        Self {
            home: Home::new(),
            page: Page::open(),
            from,
        }
    }

    fn running(from: From) -> Self {
        let server = Self::new(from);
        server.page.publishes(&server.home, &[build(1)], 1, Vec::new());
        server.install(1).unwrap();
        assert_eq!(server.home.running(), 1);
        server
    }

    fn wanted(&self) -> Wanted {
        Wanted {
            from: Some(self.page.address()),
            version: None,
            key: Some(self.home.key()),
        }
    }

    fn file(&self, build: u32) -> PathBuf {
        let file = self.home.path(&format!("taken-{build}.tar"));
        fs::write(&file, self.page.file(&file_of(build))).unwrap();
        file
    }

    fn install(&self, build: u32) -> Result<Change, Problem> {
        let request = |bundle| Install {
            bundle,
            port: None,
            key: Some(self.home.key()),
            start: true,
        };
        let manager = self.home.manager();
        match self.from {
            From::File => manager.install(&request(signed(&self.file(build))), &()),
            From::Page => manager.install_published(&self.wanted(), &request(Bundle::default()), &()),
        }
    }

    fn update(&self, build: u32) -> Result<Change, Problem> {
        let manager = self.home.manager();
        match self.from {
            From::File => manager.update(&signed(&self.file(build)), &()),
            From::Page => manager.update_published(&self.wanted(), false, &()),
        }
    }

    fn publishes(&self, builds: &[Build], number: u64, blocked: Vec<Blocked>) {
        self.page.publishes(&self.home, builds, number, blocked);
    }

    fn refused(&self, build: u32) -> Code {
        let stops = self.home.stops();
        let problem = self.update(build).unwrap_err();
        assert_eq!((self.home.running(), self.home.stops()), (1, stops), "{problem:?}");
        assert_eq!(self.downloads(), 0, "nothing refused stays: {problem:?}");
        problem.code
    }

    fn downloads(&self) -> usize {
        let folder = fs::read_dir(self.home.root().join("downloads"));
        folder.map_or(0, |entries| {
            let paths = entries.map(|entry| entry.unwrap().path());
            paths
                .filter(|path| path.extension().is_some_and(|kind| kind == "tar"))
                .count()
        })
    }
}

#[test]
fn a_release_and_a_file_install_and_update_the_same_way() {
    let steps = BOTH.map(|from| {
        let server = Server::running(from);
        server.home.forget_points();
        server.publishes(&[build(1), build(2).upgrading()], 2, Vec::new());
        let change = server.update(2).unwrap();
        assert_eq!(change.outcome, Outcome::Updated);
        assert_eq!((change.from.unwrap().build, change.to.unwrap().build), (1, 2));
        assert_eq!((server.home.running(), server.downloads()), (2, 0));
        let status = server.home.manager().status().unwrap();
        assert!(!status.release.unwrap().local_build);
        assert_eq!(server.update(2).unwrap().outcome, Outcome::AlreadyCurrent);
        let steps: Vec<Step> = server.home.points().into_iter().map(|(step, _)| step).collect();
        steps
    });
    assert_eq!(steps[0], steps[1]);
    for step in Step::UPDATE.iter().skip(1) {
        assert!(steps[0].contains(step), "{step:?}");
    }
}

#[test]
fn a_release_that_does_not_work_goes_back_from_both() {
    for from in BOTH {
        let server = Server::running(from);
        let broken = build(2).upgrading().with(Fault::StopsOnTheRealData);
        server.publishes(&[build(1), broken], 2, Vec::new());
        assert_eq!(server.update(2).unwrap_err().code, Code::UpdateWentBack, "{from:?}");
        assert_eq!((server.home.running(), server.downloads()), (1, 0));
    }
}

#[test]
fn a_changed_release_is_refused_from_both() {
    for (from, code) in [
        (From::File, Code::BundleDamaged),
        (From::Page, Code::ReleasesUnreachable),
    ] {
        let server = Server::running(from);
        server.publishes(&[build(1), build(2)], 2, Vec::new());
        let mut bytes = server.page.file(&file_of(2));
        let middle = bytes.len() * 3 / 4;
        bytes[middle] ^= 1;
        server.page.puts(&file_of(2), bytes);
        assert_eq!(server.refused(2), code, "{from:?}");
    }
}

#[test]
fn an_unsigned_release_or_one_signed_by_a_stranger_is_refused_from_both() {
    for from in BOTH {
        let server = Server::running(from);
        let stranger = Home::new();
        let bare = fs::read(server.home.bundle(&build(2))).unwrap();
        let strange = fs::read(stranger.signed(&build(2))).unwrap();
        for (number, bytes, code) in [
            (2, bare, Code::BundleUnsigned),
            (3, strange, Code::BundleSignatureUnknown),
        ] {
            let mut list = server
                .page
                .publishes(&server.home, &[build(1), build(2)], number, Vec::new());
            let sha256 = wordperch_testkit::registry::digest(&bytes).replace("sha256:", "");
            let newest = list.releases.last_mut().unwrap();
            (newest.sha256, newest.bytes) = (sha256, u64::try_from(bytes.len()).unwrap());
            server.page.lists(&list, &server.home.keys);
            server.page.puts(&file_of(2), bytes);
            assert_eq!(server.refused(2), code, "{from:?}: the list alone isn't enough");
        }
    }
}

#[test]
fn a_blocked_release_is_refused_from_both() {
    for from in BOTH {
        let server = Server::running(from);
        server.publishes(&[build(1), build(2)], 2, withdrawn(2));
        let address = Source::Releases(server.page.address());
        assert_eq!(server.home.manager().updates(Some(&address)).unwrap().newer, None);
        if from == From::File {
            assert_eq!(server.refused(2), Code::VersionBlocked);
            fs::rename(server.file(2), server.home.shelf().join("two.tar")).unwrap();
            let folder = Source::Folder(server.home.shelf());
            assert_eq!(server.home.manager().updates(Some(&folder)).unwrap().newer, None);
            continue;
        }
        assert_eq!(server.update(2).unwrap().outcome, Outcome::AlreadyCurrent);
        let named = Wanted {
            version: Some("0.1.0-2".to_owned()),
            ..server.wanted()
        };
        let problem = server.home.manager().update_published(&named, false, &()).unwrap_err();
        assert_eq!(problem.code, Code::VersionBlocked);
        assert!(problem.message.contains("loses the place"), "{problem:?}");
        assert_eq!(server.home.running(), 1);
    }
}

#[test]
fn an_older_release_is_refused_from_both() {
    for from in BOTH {
        let server = Server::running(from);
        server.publishes(&[build(0)], 2, Vec::new());
        assert_eq!(server.refused(0), Code::BundleOlder, "{from:?}");
    }
}

#[test]
fn a_list_that_was_changed_or_sent_again_is_refused() {
    let server = Server::running(From::Page);
    let (list, signature) = ("/downloads/releases.json", "/downloads/releases.json.sigstore");
    let old = (server.page.file(list), server.page.file(signature));
    server.publishes(&[build(1), build(2)], 2, withdrawn(2));
    let good = server.page.file(list);
    assert_eq!(server.update(2).unwrap().outcome, Outcome::AlreadyCurrent);

    server.page.puts(list, old.0);
    assert_eq!(
        server.refused(2),
        Code::ReleaseListRefused,
        "the signature is of another list"
    );
    server.page.puts(signature, old.1);
    assert_eq!(
        server.refused(2),
        Code::ReleaseListRefused,
        "an older list hides what was blocked"
    );

    let changed = String::from_utf8(good)
        .unwrap()
        .replace("\"build\":2,\"why\"", "\"build\":9,\"why\"");
    server.page.puts(list, changed.into_bytes());
    assert_eq!(server.refused(2), Code::ReleaseListRefused);
    server.page.puts(signature, b"{}".to_vec());
    assert_eq!(server.refused(2), Code::ReleaseListRefused);

    let stranger = Home::new();
    let page = Page::open();
    page.publishes(&stranger, &[build(3)], 9, Vec::new());
    let elsewhere = Wanted {
        from: Some(page.address()),
        ..Wanted::default()
    };
    let problem = server
        .home
        .manager()
        .update_published(&elsewhere, false, &())
        .unwrap_err();
    assert_eq!(
        problem.code,
        Code::ReleaseListRefused,
        "a mirror signs with a trusted key or not at all"
    );

    server.page.takes_away(list);
    assert_eq!(server.refused(2), Code::ReleasesUnreachable);
}

#[test]
fn a_refused_install_leaves_nothing_behind() {
    let server = Server::new(From::Page);
    server.publishes(&[build(1)], 1, withdrawn(1));
    assert_eq!(server.install(1).unwrap_err().code, Code::ReleaseMissing);
    assert!(!server.home.root().exists());
    server.publishes(&[build(1)], 2, Vec::new());
    server.page.puts(&file_of(1), vec![0; 4000]);
    assert_eq!(server.install(1).unwrap_err().code, Code::ReleasesUnreachable);
    assert!(!server.home.root().exists());
    server.publishes(&[build(1)], 3, Vec::new());
    server.home.takes_port(8785);
    let problem = server.install(1).unwrap_err();
    assert_eq!(problem.fix.as_deref(), Some("wordperch install --port <another port>"));
    assert!(!server.home.root().exists());
    server.page.takes_away(&file_of(1));
    assert_eq!(server.install(1).unwrap_err().code, Code::ReleasesUnreachable);
    assert!(!server.home.root().exists());
}

#[test]
fn a_version_can_be_chosen_and_the_newest_is_taken_without_one() {
    let server = Server::new(From::Page);
    server.publishes(&[build(1), build(2), build(3)], 1, Vec::new());
    let request = Install {
        bundle: Bundle::default(),
        port: None,
        key: Some(server.home.key()),
        start: true,
    };
    let chosen = |version: &str| Wanted {
        version: Some(version.to_owned()),
        ..server.wanted()
    };
    let manager = server.home.manager();
    let missing = manager.install_published(&chosen("0.9.0"), &request, &()).unwrap_err();
    assert_eq!(missing.code, Code::ReleaseMissing);
    manager.install_published(&chosen("0.1.0-2"), &request, &()).unwrap();
    assert_eq!(server.home.running(), 2);
    let again = manager.install_published(&chosen("0.1.0-2"), &request, &()).unwrap();
    assert_eq!(again.outcome, Outcome::AlreadyInstalled);
    let other = manager.install_published(&server.wanted(), &request, &()).unwrap_err();
    assert_eq!(other.fix.as_deref(), Some("wordperch update"));

    let planned = manager.update_published(&Wanted::default(), true, &()).unwrap();
    assert_eq!((planned.outcome, server.home.running()), (Outcome::Planned, 2));
    assert_eq!(server.downloads(), 0);
    manager.update_published(&Wanted::default(), false, &()).unwrap();
    assert_eq!(server.home.running(), 3, "it remembers where it came from");

    let folder = Source::Folder(server.home.shelf());
    manager.updates(Some(&folder)).unwrap();
    let nothing = manager.update_published(&Wanted::default(), false, &()).unwrap();
    assert_eq!(nothing.outcome, Outcome::AlreadyCurrent);
    server.home.comes_out(&build(4));
    let named = Wanted {
        version: Some("0.1.0-9".to_owned()),
        ..Wanted::default()
    };
    let missing = manager.update_published(&named, false, &()).unwrap_err();
    assert_eq!(missing.code, Code::ReleaseMissing);
    manager.update_published(&Wanted::default(), false, &()).unwrap();
    assert_eq!(server.home.running(), 4, "a chosen folder works without naming a file");
}

#[test]
fn the_app_offers_a_release_and_downloads_it_only_when_asked() {
    let server = Server::running(From::Page);
    let home = &server.home;
    server.publishes(&[build(1), build(2)], 2, Vec::new());
    server.page.heard();
    home.asks(Asks::Look, None, false).unwrap();
    let told = home.told();
    let offer = told.offer.unwrap();
    assert_eq!(offer.whats_new, ["Build 2 finds words faster."]);
    assert!(told.looked_at.is_some());
    assert_eq!(
        server.page.heard().len(),
        2,
        "looking fetches the list and its signature"
    );

    home.asks(Asks::Update, Some(&offer.release), false).unwrap();
    assert_eq!((home.running(), server.downloads()), (2, 0));

    server.page.takes_away("/downloads/releases.json");
    let problem = home.asks(Asks::Look, None, false).unwrap_err();
    assert_eq!(problem.code, Code::ReleasesUnreachable);
    let removal = Removal {
        delete_data: true,
        dry_run: false,
        confirmed: Some("wordperch".to_owned()),
    };
    home.manager().uninstall(&removal).unwrap();
    assert!(!home.root().exists());
}

fn plain(path: &str, host: &str) -> String {
    format!("GET {path} HTTP/1.1\r\naccept-encoding: identity\r\naccept: */*\r\nhost: {host}\r\n\r\n")
}

#[test]
fn looking_for_updates_sends_a_plain_download_and_nothing_else() {
    let server = Server::running(From::Page);
    server.publishes(&[build(1), build(2)], 2, Vec::new());
    let host = server.page.host();
    server
        .page
        .moves("/downloads/releases.json", "/elsewhere/releases.json");
    let look = [
        plain("/downloads/releases.json", &host),
        plain("/elsewhere/releases.json", &host),
        plain("/downloads/releases.json.sigstore", &host),
    ];

    server.page.heard();
    server.home.manager().updates(None).unwrap();
    assert_eq!(server.page.heard(), look);
    server.home.asks(Asks::Look, None, false).unwrap();
    assert_eq!(server.page.heard(), look);
    let address = Source::Releases(server.page.address());
    server.home.manager().updates(Some(&address)).unwrap();
    assert_eq!(server.page.heard(), look);

    server.update(2).unwrap();
    let mut whole = look.to_vec();
    whole.push(plain(&file_of(2), &host));
    assert_eq!(server.page.heard(), whole, "an update adds the file and nothing more");

    server.home.manager().status().unwrap();
    server.home.manager().updates(Some(&Source::ByHand)).unwrap();
    server.home.manager().updates(None).unwrap();
    assert_eq!(server.page.heard(), Vec::<String>::new());
}

#[test]
fn another_address_used_once_offers_nothing_afterwards() {
    let server = Server::running(From::Page);
    let mirror = Page::open();
    mirror.publishes(&server.home, &[build(1), build(2)], 5, Vec::new());
    let once = Wanted {
        from: Some(mirror.address()),
        ..Wanted::default()
    };
    server.home.manager().update_published(&once, true, &()).unwrap();
    server.home.manager().serving().unwrap();
    assert!(server.home.told().offer.is_none(), "its own address has nothing newer");
}

#[test]
fn the_service_that_answers_the_app_may_reach_the_page() {
    let server = Server::running(From::Page);
    let unit = fs::read_to_string(server.home.path("units").join(REQUEST_SERVICE)).unwrap();
    assert!(
        unit.contains("RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6"),
        "{unit}"
    );
}

#[test]
fn an_address_holds_a_place_and_nothing_more() {
    let server = Server::running(From::File);
    for refused in [
        "books.example.com",
        "http://books.example.com/",
        "ftp://books.example.com/",
        "https://ada:secret@books.example.com/",
        "https://books.example.com/?server=1",
        "https://books.example.com/#1",
    ] {
        let address = Source::Releases(refused.to_owned());
        let problem = server.home.manager().updates(Some(&address)).unwrap_err();
        assert_eq!(problem.code, Code::SourceRefused, "{refused}");
    }
}
