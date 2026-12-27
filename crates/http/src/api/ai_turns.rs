use std::sync::{Arc, Weak};

use wordperch_core::utf16;
use wordperch_intelligence_api::spaces::{Ledger, open};
use wordperch_intelligence_api::tasks::model::{ToolCall, ToolState};
use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::tools::{Offers, Tool, Tools as _};
use wordperch_mcp_api::turn::{
    self, Asked, Drawing, Live, LivePages, OpenPage, Said, Sight, Soon, ToolEvent, TurnBook, TurnBudget, TurnFor,
    TurnProject, Unmet, Wrote,
};
use wordperch_providers_api::BoxFuture;
use wordperch_providers_api::turns::{Card, Limit, Opened, TURN_SECONDS, ToolFn, Turn, Turns, Used};
use wordperch_voice_api::LiveTools;

use super::Api;
use super::helpers::may_be_asked;
use super::mcp::turn_answer;
use crate::Services;

mod labels;

const BUDGET: TurnBudget = TurnBudget {
    calls: 40,
    chars: 400_000,
    seconds: TURN_SECONDS,
    whole: 40,
    whole_chars: 400_000,
};

const NOTHING: TurnBudget = TurnBudget {
    calls: 0,
    chars: 0,
    seconds: TURN_SECONDS,
    whole: 0,
    whole_chars: 0,
};

const READS: &str = "get_chapter";
const TALK: TurnBudget = TurnBudget {
    calls: 24,
    chars: 400_000,
    seconds: 16 * 60,
    whole: 300,
    whole_chars: 1_200_000,
};

struct OnScreen(Arc<dyn LiveTools>);

impl LivePages for OnScreen {
    fn open(&self) -> Option<OpenPage> {
        self.0.page().map(|open| OpenPage {
            page: open.page,
            line: open.block,
        })
    }

    fn said(&self) -> Soon<Said> {
        let said = self.0.said();
        Box::pin(async move {
            let said = said.await;
            Said {
                now: said.now,
                before: said.before,
                question: said.question,
            }
        })
    }

    fn wrote(&self, wrote: Wrote) -> Soon<Sight> {
        let seen = self.0.wrote(wordperch_voice_api::Wrote {
            page: wrote.page,
            change: wrote.change,
            revision: wrote.revision,
        });
        Box::pin(async move {
            match seen.await {
                wordperch_voice_api::Sight::Unknown => Sight::Unknown,
                wordperch_voice_api::Sight::Showing => Sight::Showing,
                wordperch_voice_api::Sight::Above => Sight::Above,
                wordperch_voice_api::Sight::Below => Sight::Below,
            }
        })
    }

    fn picture(&self, name: &str) -> Option<String> {
        self.0.picture(name)
    }
}

fn drawing(tools: &Arc<dyn LiveTools>) -> Drawing {
    let listed = tools.offered().into_iter().map(|tool| Tool {
        name: tool.name,
        title: tool.title,
        description: tool.description,
        write: tool.changes,
        schema: serde_json::from_str(&tool.schema).unwrap_or_default(),
        idempotent: !tool.changes,
        removes: false,
    });
    let asked = Arc::clone(tools);
    Drawing {
        tools: listed.collect(),
        call: Arc::new(move |name, arguments| {
            let told = asked.call(name, arguments).map_err(|unmet| Unmet {
                reason: unmet.reason,
                words: unmet.words,
            })?;
            Ok(serde_json::json!({ "message": told }).to_string())
        }),
    }
}

fn live(tools: &Arc<dyn LiveTools>) -> Live {
    let asking = Arc::clone(tools);
    let Drawing { tools: listed, call } = drawing(tools);
    Live {
        tools: listed,
        call,
        question: Arc::new(move || {
            let saved = asking.question();
            Box::pin(async move {
                saved.await.map(|saved| Asked {
                    thread: saved.thread,
                    message: saved.message,
                })
            })
        }),
        pages: Arc::new(OnScreen(Arc::clone(tools))),
    }
}

pub(super) struct Desk<S: Services>(pub(super) Weak<Api<S>>);

fn project(ledger: &Ledger) -> Option<TurnProject> {
    let team = ledger.team.as_ref()?;
    let books = team.books.iter().map(|book| TurnBook {
        id: book.id.clone(),
        title: book.title.clone(),
    });
    Some(TurnProject {
        id: team.project.clone(),
        books: books.collect(),
    })
}

fn given(event: &ToolEvent, name: &str) -> Option<String> {
    let (_, value) = event.args.iter().find(|(known, _)| known == name)?;
    plain(value).filter(|text| !utf16::is_blank(text))
}

fn plain(value: &Json) -> Option<String> {
    match value {
        Json::String(text) | Json::Literal(text) => Some(text.clone()),
        Json::Null | Json::Array(_) | Json::Object(_) => None,
    }
}

fn chapter(event: &ToolEvent) -> Option<i64> {
    let read = event.tool == READS && event.state == "done" && event.numbered;
    given(event, "chapter")
        .filter(|_| read)?
        .parse()
        .ok()
        .filter(|chapter| *chapter > 0)
}

fn shown<S: Services>(event: ToolEvent, project: Option<&TurnProject>) -> ToolCall {
    let told = |name: &str| match event.tool.as_str() {
        _ if name == "book_id" => false,
        "remember" => name == "text" && event.state == "done",
        "list_chats" | "read_chat" | "forget" | "read_page" | "change_page" | "link_pages" | "undo_page_change"
        | "change_note_rules" | "try_note_rules" | "keep_note_trial" | "describe_helper" | "change_helper" => false,
        "write_page" | "show" => name == "title",
        READS | "recap" => event.numbered || !["chapter", "from", "to"].contains(&name),
        _ => true,
    };
    let args = event.args.iter().filter(|(name, _)| told(name));
    let input: Vec<String> = args.filter_map(|(_, value)| plain(value)).collect();
    ToolCall {
        label: labels::label::<S>(&event, project),
        call_id: event.call_id,
        tool: event.tool,
        input: input.join(", "),
        state: match event.state {
            "done" => ToolState::Done,
            "failed" => ToolState::Failed,
            "refused" => ToolState::Refused,
            _ => ToolState::Running,
        },
        result: event.summary,
        count: event.count,
        chars: (event.chars > 0).then_some(event.chars),
        seconds: None,
    }
}

fn offers_helpers<S: Services>(api: &Api<S>, turn: &Turn) -> bool {
    let shows = match &turn.live {
        Some(tools) => tools.cards(),
        None => !turn.spoken && turn.thread.is_some(),
    };
    let asked = || {
        let store = api.store()?;
        store.read(|db| may_be_asked::<S>(db, &turn.reader))
    };
    !turn.bare && shows && asked().unwrap_or(false)
}

impl<S: Services> Turns for Desk<S> {
    fn open(&self, turn: Turn, used: ToolFn) -> Opened {
        let Some(api) = self.0.upgrade() else {
            return Opened::default();
        };
        let helpers = offers_helpers(&api, &turn);
        let live = turn.live.as_ref().map(live);
        let drawing = turn.drawing.as_ref().filter(|_| turn.book.is_some()).map(drawing);
        let may_act = turn.spoken || turn.live.is_none();
        let tools = turn.live;
        let reaches = |book: &str| api.floor.reaches(&turn.reader, book);
        let acts = may_act && turn.book.as_deref().is_some_and(reaches);
        let ledger = api.ledgers.of(&turn.reader, &turn.id);
        let project = ledger.as_ref().and_then(|ledger| project(&open(ledger)));
        let chats = (turn.book.is_some() || project.is_some()) && ledger.is_some();
        let mut names = S::McpTools::turn_names(Offers {
            nothing: turn.bare,
            book: turn.book.is_some(),
            acts,
            chats,
            passage: turn.passage.is_some(),
            project: project.is_some(),
            pages: turn.thread.is_some() || live.is_some(),
            helpers,
        });
        let extra = live.iter().map(|live| &live.tools);
        let extra = extra.chain(drawing.iter().map(|drawing| &drawing.tools));
        names.extend(extra.flatten().map(|tool| tool.name));
        let budget = match (turn.bare, turn.spoken) {
            (true, _) => NOTHING,
            (false, true) => TALK,
            (false, false) => BUDGET,
        };
        let asked = TurnFor {
            reader: turn.reader,
            book: turn.book,
            project: project.clone(),
            thread: turn.thread,
            turn: turn.id,
            live,
            drawing,
            passage: turn.passage,
            spoken: turn.spoken,
            acts,
            chats,
            helpers,
            result_bytes: turn.result_bytes,
        };
        let listener = Box::new(move |event: ToolEvent| {
            if let Some((tools, chapter)) = tools.as_ref().zip(chapter(&event)) {
                tools.opened(chapter);
            }
            let spent = event.spent.map(|limit| match limit {
                turn::Limit::Steps => Limit::Steps,
                turn::Limit::Text => Limit::Text,
            });
            let card = event.card.clone().map(|card| Card {
                kind: card.kind,
                id: card.id,
                data: card.data,
            });
            if let Some((tools, card)) = tools.as_ref().zip(card.as_ref()) {
                let part = serde_json::json!({ "type": "card", "kind": card.kind, "data": card.data });
                tools.card(&part.to_string());
            }
            used(Used {
                card,
                call: shown::<S>(event, project.as_ref()),
                spent,
            });
        });
        let Ok(token) = api.turns.mint(asked, budget, listener) else {
            return Opened::default();
        };
        Opened {
            token,
            names: names.into_iter().map(str::to_owned).collect(),
        }
    }

    fn renew(&self, token: &str) {
        if let Some(grant) = self.0.upgrade().and_then(|api| api.turns.grant(token)) {
            grant.renew();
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
