use wordperch_core::language::Language;

use super::{AccountChange, By, LoanEnd, Machine, Matter, Reaches, Told, Words, chapter};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const YOURS: &str = "Your place, notes and highlights stay yours.";

fn reader(name: Option<&str>) -> &str {
    name.unwrap_or("A reader")
}

const fn machine(machine: Machine) -> &'static str {
    match machine {
        Machine::Phone => "A phone",
        Machine::Tablet => "A tablet",
        Machine::Browser => "A browser",
        Machine::Tv => "A TV",
        Machine::Unknown => "A device",
    }
}

pub(super) fn day(month: u8, day: u8) -> String {
    let month = usize::from(month.saturating_sub(1)) % MONTHS.len();
    format!("{} {day}", MONTHS.get(month).copied().unwrap_or_default())
}

fn loan_ended(title: &str, why: &LoanEnd) -> Words {
    let body = match why {
        LoanEnd::WentBack(to) => format!("It went back to {}. {YOURS}", reader(to.as_deref())),
        LoanEnd::LenderLostIt(lender) => format!("{} can no longer open it. {YOURS}", reader(lender.as_deref())),
        LoanEnd::LendingOff => format!("Your server's owner turned lending off. {YOURS}"),
    };
    Words::new(format!("Your loan of {title} has ended"), body)
}

fn account(by: &By, change: &AccountChange) -> Words {
    let who = match by {
        By::You => "You",
        By::Admin(name) => name.as_deref().unwrap_or("An admin"),
        By::ServerCode => "Someone with the code from the server computer",
    };
    let (title, did) = match change {
        AccountChange::NewCode { replaces } => (
            "New sign-in code for your account",
            if *replaces {
                "made a new sign-in code for your account. Using it sets a new password and signs out your devices."
                    .to_owned()
            } else {
                "made a sign-in code for your account. Whoever uses it can sign in as you.".to_owned()
            },
        ),
        AccountChange::SignedOut { device } => (
            "One of your devices was signed out",
            format!(
                "signed you out on {}. Your books, notes and progress stay in your account.",
                device.as_deref().unwrap_or("one of your devices")
            ),
        ),
        AccountChange::ProviderUnlinked => (
            "Your sign-in changed",
            "unlinked your account from the other sign-in service, so you can\u{2019}t sign in with it any more."
                .to_owned(),
        ),
        AccountChange::NowAdmin => (
            "You\u{2019}re an admin now",
            "made you an admin. You can open Your server and manage it.".to_owned(),
        ),
        AccountChange::NowReader => (
            "You\u{2019}re no longer an admin",
            "changed your role from Admin to Reader. You can\u{2019}t open Your server any more.".to_owned(),
        ),
    };
    Words::new(
        title,
        format!("{who} {did} If you didn\u{2019}t expect this, ask whoever runs your server."),
    )
}

fn waits(number: Option<i32>, reaches: &Reaches) -> Words {
    let numbered = number.map(|number| chapter(number, Language::English));
    let later = numbered.as_deref().unwrap_or("a later chapter");
    let body = match reaches {
        Reaches::PlaceIsPast => format!(
            "Your place is past {}, but WordPerch hasn't seen you read that far here. In the book's X-Ray, Count up to my place opens it.",
            numbered.as_deref().unwrap_or("that chapter")
        ),
        Reaches::NotYet { title } => {
            format!("It talks about {title} up to {later}, so it opens when you get there.")
        }
    };
    Words::new(format!("A reply waits for {later}"), body)
}

fn draft(from: Option<&str>, chapter: Option<&str>, title: &str, written: Option<&str>) -> Words {
    let place = chapter.map_or_else(|| title.to_owned(), |chapter| format!("{chapter} in {title}"));
    Words::new(
        format!("Finish your note from {}", from.unwrap_or("another device")),
        match written {
            None => format!("A note at {place}, still to write."),
            Some(written) => format!("\u{201c}{written}\u{201d}, at {place}."),
        },
    )
}

fn replied(about: &Matter, reply: &str) -> Words {
    let what = match about {
        Matter::Idea => "idea".to_owned(),
        Matter::Problem => "problem report".to_owned(),
        Matter::Book(title) => format!("report about {}", title.as_deref().unwrap_or("a book")),
    };
    Words::new(format!("Your admin replied to your {what}"), reply)
}

fn asks_to_open(person: Option<&str>, kind: Machine, name: Option<&str>) -> Words {
    let whose = person.map_or_else(String::new, |person| format!("{person}: "));
    let named = name.unwrap_or_else(|| machine(kind));
    Words::new(
        if person.is_some() {
            "Another admin needs you"
        } else {
            "Is this you?"
        },
        format!(
            "{whose}{named} asked to open Your server. Open WordPerch on a phone that already can, within five \
                     minutes, to answer."
        ),
    )
}

fn looked(about: &Matter, done: bool, said: &str) -> Words {
    let what = match about {
        Matter::Idea => "idea",
        Matter::Problem => "problem report",
        Matter::Book(_) => "book report",
    };
    let did = if done { "dealt with" } else { "read" };
    Words::new(
        format!("Your admin {did} your {what}"),
        format!("\u{201c}{said}\u{201d}"),
    )
}

pub(super) fn words(told: &Told) -> Words {
    match told {
        Told::Lent {
            by,
            title,
            month,
            day: date,
        } => Words::new(
            format!("{} lent you {title}", reader(by.as_deref())),
            format!(
                "It's yours to read until {}. Your place, notes and highlights stay yours after you give it back.",
                day(*month, *date)
            ),
        ),
        Told::GaveBack { by, title } => Words::new(
            format!("{} gave back {title}", reader(by.as_deref())),
            "It's no longer lent to anyone.",
        ),
        Told::AskedBack { by, title } => Words::new(format!("{} asked for {title} back", reader(by.as_deref())), YOURS),
        Told::LoanEnded { title, why } => loan_ended(title, why),
        Told::LoanIsBack { by, title } => Words::new(
            format!("{title} is back"),
            format!("{}'s loan ended.", reader(by.as_deref())),
        ),
        Told::Replied { about, reply } => replied(about, reply),
        Told::SignedIn { machine: kind, name } => Words::new(
            "New sign-in to your account",
            format!(
                "{} just signed in. If it wasn\u{2019}t you, sign it out.",
                name.as_deref().unwrap_or_else(|| machine(*kind))
            ),
        ),
        Told::AsksToOpen {
            person,
            machine: kind,
            name,
        } => asks_to_open(person.as_deref(), *kind, name.as_deref()),
        Told::AccountChanged { by, change } => account(by, change),
        Told::ServerAlert { title, cause, .. } => Words::new(title, cause),
        Told::BooksAdded { count, first } => Words::new(
            format!("{count} new books on your server"),
            format!("Including {first}. Added by your server's admin."),
        ),
        Told::BookAdded { title } => Words::new(format!("{title} is in your library"), "Added to your server."),
        Told::XrayReady { title } => Words::new(
            format!("{title}'s X-Ray is ready"),
            "People, places and recaps, up to where you are.",
        ),
        Told::Looked { about, done, said } => looked(about, *done, said),
        Told::ReplyWaits { chapter, reaches } => waits(*chapter, reaches),
        Told::Draft {
            from,
            chapter,
            title,
            written,
        } => draft(from.as_deref(), chapter.as_deref(), title, written.as_deref()),
        Told::News { count, last } => Words::new(format!("{count} new things in your Inbox"), last),
        Told::AlertsWork { device } => Words::new(
            format!("Alerts work on {device}"),
            "News from your server will arrive here, even while WordPerch is closed.",
        ),
        Told::IsItYou { tv } => Words::new(format!("Is it you at {tv}?"), "Open WordPerch to say yes."),
        Told::PluginReady { name } => Words::new(format!("{name} is ready"), "Sign in to start using it."),
    }
}
