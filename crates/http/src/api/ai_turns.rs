use std::sync::Weak;

use wordperch_intelligence_api::providers::BoxFuture;
use wordperch_intelligence_api::providers::turns::{Opened, ToolFn, Turn, Turns};
use wordperch_intelligence_api::tasks::model::{ToolCall, ToolState};
use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::tools::{PASSAGE_TOOL, Tools as _};
use wordperch_mcp_api::turn::{ToolEvent, TurnBudget, TurnFor};

use super::Api;
use super::mcp::turn_answer;
use crate::Services;

const BUDGET: TurnBudget = TurnBudget {
    calls: 40,
    chars: 400_000,
    seconds: 600,
};

const SPOKEN: TurnBudget = TurnBudget {
    calls: 200,
    chars: 1_200_000,
    seconds: 15 * 60,
};

pub(super) struct Desk<S: Services>(pub(super) Weak<Api<S>>);

fn plain(value: &Json) -> Option<String> {
    match value {
        Json::String(text) | Json::Literal(text) => Some(text.clone()),
        Json::Null | Json::Array(_) | Json::Object(_) => None,
    }
}

fn shown<S: Services>(event: ToolEvent) -> ToolCall {
    let told = |name: &str| match event.tool.as_str() {
        "remember" => name == "text" && event.state == "done",
        "list_chats" | "read_chat" => false,
        _ => true,
    };
    let args = event.args.iter().filter(|(name, _)| told(name));
    let input: Vec<String> = args.filter_map(|(_, value)| plain(value)).collect();
    ToolCall {
        label: S::McpTools::turn_title(&event.tool).to_owned(),
        call_id: event.call_id,
        tool: event.tool,
        input: input.join(", "),
        state: match event.state {
            "done" => ToolState::Done,
            "failed" => ToolState::Failed,
            _ => ToolState::Running,
        },
        result: event.summary,
        count: event.count,
        chars: (event.chars > 0).then_some(event.chars),
        seconds: None,
    }
}

impl<S: Services> Turns for Desk<S> {
    fn open(&self, turn: Turn, used: ToolFn) -> Opened {
        let Some(api) = self.0.upgrade() else {
            return Opened::default();
        };
        let acts = turn
            .book
            .as_deref()
            .is_some_and(|book| api.floor.reaches(&turn.reader, book));
        let mut names = S::McpTools::turn_names(turn.book.is_some(), acts);
        names.extend(turn.passage.as_ref().map(|_| PASSAGE_TOOL));
        let budget = if turn.spoken { SPOKEN } else { BUDGET };
        let asked = TurnFor {
            reader: turn.reader,
            book: turn.book,
            thread: turn.thread,
            turn: turn.id,
            passage: turn.passage,
            spoken: turn.spoken,
            acts,
        };
        let listener = Box::new(move |event: ToolEvent| used(shown::<S>(event)));
        let Ok(token) = api.turns.mint(asked, budget, listener) else {
            return Opened::default();
        };
        Opened {
            token,
            names: names.into_iter().map(str::to_owned).collect(),
        }
    }

    fn close(&self, token: &str) {
        if let Some(grant) = self.0.upgrade().and_then(|api| api.turns.grant(token)) {
            grant.revoke();
        }
    }

    fn answer(&self, authorization: String, body: String) -> BoxFuture<'static, (u16, String)> {
        let api = self.0.upgrade();
        Box::pin(async move {
            let Some(api) = api else {
                return (503, String::new());
            };
            let (status, body) = turn_answer(&api, &authorization, body.as_bytes()).await;
            (status, body.unwrap_or_default())
        })
    }
}
