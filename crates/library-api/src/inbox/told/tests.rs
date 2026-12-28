use super::*;

fn name() -> String {
    "Ada".to_owned()
}

fn title() -> String {
    "The Lantern Coast".to_owned()
}

fn every() -> Vec<Told> {
    [of_books(), of_helpers(), of_people()].concat()
}

fn of_books() -> Vec<Told> {
    let mut all = vec![
        Told::Lent {
            by: Some(name()),
            title: title(),
            month: 3,
            day: 7,
        },
        Told::GaveBack {
            by: None,
            title: title(),
        },
        Told::AskedBack {
            by: Some(name()),
            title: title(),
        },
        Told::LoanIsBack {
            by: None,
            title: title(),
        },
        Told::BooksAdded {
            count: 4,
            first: title(),
        },
        Told::BookAdded { title: title() },
        Told::XrayReady { title: title() },
    ];
    for why in [
        LoanEnd::WentBack(None),
        LoanEnd::LenderLostIt(Some(name())),
        LoanEnd::LendingOff,
    ] {
        all.push(Told::LoanEnded { title: title(), why });
    }
    all
}

fn of_helpers() -> Vec<Told> {
    vec![
        Told::News {
            count: 4,
            last: "x".to_owned(),
        },
        Told::AlertsWork {
            device: "Phone".to_owned(),
        },
        Told::IsItYou { tv: "Den".to_owned() },
        Told::PluginReady {
            name: "ChatGPT".to_owned(),
        },
        Told::Draft {
            from: None,
            chapter: None,
            title: title(),
            written: None,
        },
        Told::Draft {
            from: Some(name()),
            chapter: Some("Prologue".to_owned()),
            title: title(),
            written: Some("x".to_owned()),
        },
        Told::ReplyWaits {
            chapter: None,
            reaches: Reaches::PlaceIsPast,
        },
        Told::ReplyWaits {
            chapter: Some(3),
            reaches: Reaches::PlaceIsPast,
        },
        Told::ReplyWaits {
            chapter: Some(3),
            reaches: Reaches::NotYet { title: title() },
        },
    ]
}

fn of_people() -> Vec<Told> {
    let mut all = Vec::new();
    for about in [Matter::Idea, Matter::Problem, Matter::Book(None)] {
        let (done, said) = (about == Matter::Idea, "x".to_owned());
        all.push(Told::Replied {
            about: about.clone(),
            reply: "x".to_owned(),
        });
        all.push(Told::Looked { about, done, said });
    }
    for machine in [
        Machine::Phone,
        Machine::Tablet,
        Machine::Browser,
        Machine::Tv,
        Machine::Unknown,
    ] {
        all.push(Told::SignedIn { machine, name: None });
        for person in [None, Some(name())] {
            all.push(Told::AsksToOpen {
                person,
                machine,
                name: None,
            });
        }
    }
    for by in [By::You, By::Admin(None), By::ServerCode] {
        for change in [
            AccountChange::NewCode { replaces: true },
            AccountChange::NewCode { replaces: false },
            AccountChange::SignedOut { device: None },
            AccountChange::ProviderUnlinked,
            AccountChange::NowAdmin,
            AccountChange::NowReader,
        ] {
            all.push(Told::AccountChanged { by: by.clone(), change });
        }
    }
    all
}

#[test]
fn everything_told_is_said_in_both_languages_and_survives_being_kept() {
    for told in every() {
        let (english, spanish) = (told.words(Language::English), told.words(Language::Spanish));
        assert!(!english.title.is_empty() && !spanish.title.is_empty(), "{told:?}");
        assert_ne!(english.title, spanish.title);
        assert!(english.body != spanish.body || english.body == "x", "{told:?}");
        let kept = told.kept().unwrap();
        assert_eq!(Told::read(&kept).as_ref(), Some(&told), "{kept}");
    }
}

#[test]
fn every_server_alert_is_known_in_spanish_and_a_new_one_keeps_its_own_words() {
    let alert = |kind: &str, name: &str| Told::ServerAlert {
        kind: kind.to_owned(),
        name: name.to_owned(),
        title: "Title".to_owned(),
        cause: "Cause".to_owned(),
    };
    for kind in [
        "backup_failed",
        "backup_missing",
        "copy_failed",
        "copy_gone",
        "disk_full",
        "library_silent",
        "approval_waiting",
        "server_update",
        "update_failed",
        "address_trouble",
        "sign_in_ends",
    ] {
        let words = alert(kind, "2").words(Language::Spanish);
        assert!(words.title != "Title" && words.body != "Cause", "{kind}");
        assert_eq!(alert(kind, "2").words(Language::English), Words::new("Title", "Cause"));
    }
    assert_eq!(
        alert("disk_full", "93%").words(Language::Spanish).title,
        "Tu servidor está lleno al 93 %"
    );
    assert_eq!(
        alert("later", "").words(Language::Spanish),
        Words::new("Title", "Cause")
    );
}

#[test]
fn sentences_join_who_did_it_and_what_changed() {
    let told = Told::AccountChanged {
        by: By::You,
        change: AccountChange::SignedOut { device: None },
    };
    assert_eq!(
        told.words(Language::Spanish).body,
        "Has cerrado tu sesión en uno de tus dispositivos. Tus libros, tus notas y tu progreso siguen en tu cuenta. Si no lo esperabas, pregunta al administrador de tu servidor."
    );
    let lent = Told::Lent {
        by: None,
        title: "Oil".to_owned(),
        month: 12,
        day: 1,
    };
    assert!(lent.words(Language::English).body.contains("until December 1."));
    assert!(lent.words(Language::Spanish).body.contains("hasta el 1 de diciembre."));
}

#[test]
fn a_browser_is_named_in_the_readers_language() {
    let works = |device: &str| Told::AlertsWork {
        device: device.to_owned(),
    };
    let title = |device: &str, language| works(device).words(language).title;
    assert_eq!(
        title("Chrome on Linux", Language::English),
        "Alerts work on Chrome on Linux"
    );
    assert_eq!(
        title("Chrome on Linux", Language::Spanish),
        "Las notificaciones funcionan en Chrome en Linux"
    );
    assert_eq!(
        title("Notes on paper", Language::Spanish),
        "Las notificaciones funcionan en Notes on paper"
    );
}

#[test]
fn facts_a_newer_server_kept_are_left_unread() {
    assert_eq!(Told::read(r#"{"somethingNew":{"title":"Oil"}}"#), None);
    assert_eq!(Told::read("not facts"), None);
}

#[test]
fn a_browser_named_by_the_server_is_named_in_the_readers_language() {
    let body = |name: &str, language| {
        let told = Told::SignedIn {
            machine: Machine::Browser,
            name: Some(name.to_owned()),
        };
        told.words(language).body
    };
    assert!(body("Chrome on Linux", Language::English).starts_with("Chrome on Linux just"));
    assert!(body("Chrome on Linux", Language::Spanish).contains("en Chrome en Linux. Si"));
    assert!(body("Safari on iPhone", Language::Spanish).contains("en Safari en iPhone. Si"));
    assert!(body("Ada on tour", Language::Spanish).contains("en Ada on tour. Si"));
}
