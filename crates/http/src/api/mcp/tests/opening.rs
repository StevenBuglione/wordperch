use wordperch_intelligence_api::voice::{Open, Opening, VoiceCalls as _, opening};

use super::*;
use wordperch_voice_api::{Abilities, About as Agent, Behind, Codes, Opened, Payer, Pending, Refusal, VoiceAgent};

use crate::Tested;
use crate::api::voice::{about, briefed};

fn open(href: &str, offset: usize, shows: bool) -> Open {
    let asked = json!({"type": "open", "bookId": LANTERN, "href": href, "offset": offset, "numbered": true,
        "live": true, "shows": shows});
    let Opening::Open(open) = opening(Some(&asked.to_string())) else {
        panic!("opens")
    };
    open
}

#[derive(Debug)]
struct Voice(Agent, Abilities);

impl Voice {
    fn new(hands_off: bool) -> Self {
        let named = || "simulated".to_owned();
        let about = Agent {
            id: named(),
            name: named(),
            label: named(),
            monogram: named(),
            destination: named(),
            supplier: None,
            connects: None,
            kept: None,
            payer: Payer::Nobody,
            asks: false,
            route: named(),
            provider: named(),
            account: None,
            sign_in: None,
            codes: Codes::default(),
        };
        let able = Abilities {
            hands_off,
            ..Abilities::default()
        };
        Self(about, able)
    }
}

impl VoiceAgent for Voice {
    fn about(&self) -> &Agent {
        &self.0
    }

    fn abilities(&self) -> &Abilities {
        &self.1
    }

    fn refusal<'a>(&'a self, _: &'a str) -> Pending<'a, Option<Refusal>> {
        Box::pin(async { None })
    }

    fn open<'a>(
        &'a self,
        _: &'a str,
        _: wordperch_harness_api::Conversation,
        _: Option<Behind>,
    ) -> Pending<'a, Opened> {
        Box::pin(async { panic!("nothing opens here") })
    }
}

impl World {
    async fn briefed(&self, open: &Open, hands_off: bool) -> wordperch_store::Result<Option<String>> {
        let mut found = about::<Tested>(&self.db, "r1", (LANTERN, Some("e1")), open)?;
        "The Lantern".clone_into(&mut found.title);
        Ok(briefed(&found, &Voice::new(hands_off)).await)
    }
}

#[tokio::test]
async fn the_agent_behind_a_voice_is_told_where_the_reader_is_and_nothing_later() {
    let world = World::new();
    world.read_into_the_second_chapter();
    let told = world.briefed(&open("two", 400, true), true).await.unwrap().unwrap();
    assert!(told.contains("They are at chapter 2, of 3 chapters."), "{told}");
    assert!(
        told.contains("2. The Ferry") && told.contains("- Jory Vale (person), chapter 2"),
        "{told}"
    );
    for later in ["The Fire", "Corvane", "Secret", "Gate 40"] {
        assert!(!told.contains(later), "{later} is still ahead:\n{told}");
    }
}

#[test]
fn the_page_a_voice_is_given_ends_where_the_reader_is() {
    let world = World::new();
    world.read_into_the_second_chapter();
    let page = |href: &str, offset| {
        <Tested as Services>::AiVoice::passage::<crate::Ports<Tested>>(&world.db, "r1", LANTERN, href, offset).unwrap()
    };
    let read = chapters()[1].1.get(..500).unwrap().to_owned();
    for (href, offset) in [("two", 400), ("two", 2_000), ("three", 100)] {
        let given = page(href, offset);
        for gate in 1..=60 {
            let gate = format!("Gate {gate}:");
            assert!(
                !given.contains(&gate) || read.contains(&gate),
                "{gate} is still ahead:\n{given}"
            );
        }
        assert!(!given.contains("Secret") && !given.contains("Corvane"), "{given}");
    }
    assert!(page("two", 400).contains("Gate 1:"), "the page itself is given");
}

#[tokio::test]
async fn a_page_counts_in_the_brief_only_once_it_is_turned() {
    let world = World::new();
    world.read_into_the_second_chapter();
    let told = world.briefed(&open("three", 0, true), true).await.unwrap().unwrap();
    assert!(!told.contains("Secret") && !told.contains("Corvane"), "{told}");
    let turn = "INSERT OR REPLACE INTO confirmed_reading_range VALUES('r1','e1',?,0,?)";
    let rest = chapters()[1].1.len();
    world.db.execute(turn, rusqlite::params!["two", at(rest)]).unwrap();
    world.db.execute(turn, rusqlite::params!["three", 200]).unwrap();
    let told = world.briefed(&open("three", 100, true), true).await.unwrap().unwrap();
    assert!(told.contains("The Fire") && told.contains("Secret 1:"), "{told}");
}

#[tokio::test]
async fn only_an_agent_that_works_with_the_book_open_is_briefed() {
    let world = World::new();
    let nothing_read = world.briefed(&open("one", 0, true), true).await.unwrap();
    assert_eq!(nothing_read, None);
    world.read_into_the_second_chapter();
    assert_eq!(world.briefed(&open("two", 400, true), false).await.unwrap(), None);
    assert_eq!(world.briefed(&open("two", 400, false), true).await.unwrap(), None);
}

#[tokio::test]
async fn a_private_book_is_never_in_a_brief() {
    let world = World::new();
    world.read_into_the_second_chapter();
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('r1',?,1,1)";
    world.db.execute(private, [LANTERN]).unwrap();
    let refused = world.briefed(&open("two", 400, true), true).await;
    assert!(
        matches!(refused, Err(wordperch_store::Error::Failure("book_private"))),
        "{refused:?}"
    );
}
