#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use std::task::{Context, Poll, Waker};

use wordperch_voice_api::{
    About, Codes, LiveTool, LiveTools, Obstacle, OpenPage, Payer, Pending, Said, Sight, Unmet, Wrote,
};

#[derive(Debug)]
struct Fewest;

impl LiveTools for Fewest {
    fn offered(&self) -> Vec<LiveTool> {
        Vec::new()
    }

    fn call(&self, _name: &str, _arguments: &str) -> Result<String, Unmet> {
        Ok(String::new())
    }

    fn opened(&self, _chapter: i64) {}
}

fn at_once<T>(mut pending: Pending<'_, T>) -> T {
    match pending.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
    .expect("an answer without waiting")
}

#[test]
fn tools_that_know_nothing_of_a_page_or_question_say_so_at_once() {
    let tools = Fewest;
    tools.thought("a thought", true);
    tools.used("a step");
    assert_eq!(at_once(tools.question()), None);
    assert_eq!(tools.page(), None::<OpenPage>);
    assert_eq!(at_once(tools.said()), Said::default());
    let wrote = Wrote {
        page: "notes".into(),
        change: "added".into(),
        revision: 2,
    };
    assert_eq!(at_once(tools.wrote(wrote)), Sight::Unknown);
    assert_eq!(tools.picture("map"), None);
}

#[test]
fn a_voice_names_itself_in_everything_it_tells_the_reader() {
    let about = About {
        id: "voice".into(),
        name: "Juniper".into(),
        label: "Juniper".into(),
        monogram: "J".into(),
        destination: "here".into(),
        supplier: None,
        connects: None,
        kept: None,
        payer: Payer::Nobody,
        asks: false,
        route: "local".into(),
        provider: "local".into(),
        account: None,
        sign_in: None,
        codes: Codes::default(),
    };
    assert_eq!(about.dropped(), "Juniper's voice stopped. Tap Reconnect to try again.");
    assert_eq!(
        about.not_allowed(),
        "WordPerch stopped the call because it couldn't keep Juniper to WordPerch's own tools."
    );
    assert_eq!(
        about.not_started(),
        "Juniper's voice can't start on this server right now. Try again later."
    );
    assert_eq!(
        (about.codes.dropped, about.codes.unavailable),
        ("voice_dropped", "voice_unavailable")
    );
}

#[test]
fn each_obstacle_has_the_name_the_apps_know() {
    let names = [
        Obstacle::Off,
        Obstacle::NotForYou,
        Obstacle::SignedOut,
        Obstacle::Unavailable,
    ]
    .map(Obstacle::name);
    assert_eq!(names, ["off", "not_for_you", "signed_out", "unavailable"]);
}
