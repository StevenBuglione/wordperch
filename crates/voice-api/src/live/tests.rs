use std::task::{Context, Poll, Waker};

use super::*;

#[derive(Debug)]
struct OnlyReads;

impl LiveTools for OnlyReads {
    fn offered(&self) -> Vec<LiveTool> {
        Vec::new()
    }
    fn call(&self, name: &str, _arguments: &str) -> Result<String, Unmet> {
        Err(Unmet {
            reason: "unknown_tool",
            words: format!("There is no {name}."),
        })
    }
    fn opened(&self, _chapter: i64) {}
}

fn answered<T>(mut asked: Pending<'_, T>) -> Option<T> {
    match asked.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

#[test]
fn tools_without_a_page_or_a_conversation_say_so_at_once() {
    let tools = Behind {
        book: None,
        thread: None,
        id: "call".to_owned(),
        tools: Arc::new(OnlyReads),
    }
    .tools;
    tools.opened(3);
    tools.thought("Let me look", true);
    tools.used("search");
    assert_eq!(tools.offered(), []);
    assert_eq!(
        tools.call(GO_ON, "{}").map_err(|unmet| unmet.reason),
        Err("unknown_tool")
    );
    assert_eq!(tools.page(), None);
    assert_eq!(tools.picture("heron"), None);
    assert_eq!(answered(tools.question()), Some(None));
    assert_eq!(answered(tools.said()), Some(Said::default()));
}

#[test]
fn a_change_nobody_can_see_is_not_said_to_be_on_the_screen() {
    let wrote = Wrote {
        page: "notes".to_owned(),
        change: "added".to_owned(),
        revision: 2,
    };
    assert_eq!(answered(OnlyReads.wrote(wrote)), Some(Sight::Unknown));
}
