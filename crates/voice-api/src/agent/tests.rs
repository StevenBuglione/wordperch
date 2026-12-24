use std::task::{Context, Poll, Waker};

use super::*;

#[derive(Debug)]
struct Quiet {
    about: About,
    abilities: Abilities,
}

impl Talking for Quiet {
    fn say(&mut self, _input: Input) -> Pending<'_, ()> {
        Box::pin(async {})
    }
    fn heard(&mut self) -> Pending<'_, Option<Output>> {
        Box::pin(async { None })
    }
    fn close(self: Box<Self>) -> Pending<'static, ()> {
        Box::pin(async {})
    }
}

impl VoiceAgent for Quiet {
    fn about(&self) -> &About {
        &self.about
    }
    fn abilities(&self) -> &Abilities {
        &self.abilities
    }
    fn refusal<'a>(&'a self, _reader: &'a str) -> Pending<'a, Option<Refusal>> {
        Box::pin(async { None })
    }
    fn open<'a>(&'a self, _reader: &'a str, _talk: Conversation, _behind: Option<Behind>) -> Pending<'a, Opened> {
        Box::pin(async {
            Ok::<Box<dyn Talking>, _>(Box::new(Self {
                about: self.about.clone(),
                abilities: self.abilities.clone(),
            }))
        })
    }
}

fn answered<T>(mut asked: Pending<'_, T>) -> Option<T> {
    match asked.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

fn named(id: &str) -> VoiceName {
    VoiceName {
        id: id.to_owned(),
        name: id.to_owned(),
        language: None,
        description: None,
    }
}

fn quiet() -> Quiet {
    Quiet {
        about: About {
            id: "wren".to_owned(),
            name: "Wren".to_owned(),
            label: "Wren".to_owned(),
            monogram: "W".to_owned(),
            destination: "voice.example".to_owned(),
            supplier: None,
            connects: None,
            kept: None,
            payer: Payer::Nobody,
            asks: false,
            route: "server".to_owned(),
            provider: "wren".to_owned(),
            account: None,
            sign_in: None,
            codes: Codes::default(),
        },
        abilities: Abilities {
            voices: vec![named("alto"), named("bass")],
            ..Abilities::default()
        },
    }
}

#[test]
fn a_voice_that_is_gone_gives_way_to_the_first() {
    let abilities = quiet().abilities;
    assert_eq!(abilities.voice(Some("bass")).as_deref(), Some("bass"));
    assert_eq!(abilities.voice(Some("tenor")).as_deref(), Some("alto"));
    assert_eq!(abilities.voice(None).as_deref(), Some("alto"));
    assert_eq!(Abilities::default().voice(Some("bass")), None);
}

#[test]
fn what_went_wrong_names_the_voice() {
    let about = quiet().about;
    for words in [about.dropped(), about.not_allowed(), about.not_started()] {
        assert!(words.contains("Wren"), "{words}");
    }
    assert_eq!(
        (about.codes.dropped, about.codes.unavailable),
        ("voice_dropped", "voice_unavailable")
    );
}

#[test]
fn every_obstacle_has_its_own_name() {
    let all = [
        Obstacle::Off,
        Obstacle::NotForYou,
        Obstacle::SignedOut,
        Obstacle::Unavailable,
    ];
    assert_eq!(
        all.map(Obstacle::name),
        ["off", "not_for_you", "signed_out", "unavailable"]
    );
}

#[test]
fn an_agent_that_prepares_nothing_still_opens_and_never_waited() {
    let agent = quiet();
    agent.stand_by("ann");
    assert_eq!(agent.about().id, "wren");
    assert_eq!(agent.abilities().voices.len(), 2);
    assert_eq!(answered(agent.refusal("ann")), Some(None));
    let talk = Conversation::default();
    let mut talking = answered(agent.open("ann", talk, None)).and_then(Result::ok);
    let line = talking.as_mut().map(|line| (line.waited(), answered(line.heard())));
    assert!(matches!(line, Some((None, Some(None)))));
    assert_eq!(
        talking.as_mut().and_then(|line| answered(line.say(Input::Stop))),
        Some(())
    );
    assert_eq!(talking.and_then(|line| answered(line.close())), Some(()));
}
