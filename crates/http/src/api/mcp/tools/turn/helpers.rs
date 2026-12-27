use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_contract::types::HelperChange;
use wordperch_intelligence_api::rules::book_tools::{UNTRUSTED, many};
use wordperch_intelligence_api::rules::conversation::HELPER_CHANGE;
use wordperch_intelligence_api::rules::page_talk;
use wordperch_intelligence_api::tasks::model::{Message, Role};
use wordperch_mcp_api::json::Json;
use wordperch_mcp_api::rpc::{Arguments, Bad};
use wordperch_mcp_api::turn::{Card, TurnGrant};

use super::super::super::super::Api;
use super::super::super::super::helpers::{Asking, Told, WORDS_AT_ONCE, by_an_agent};
use super::super::{Fail, acts, failure};
use super::{Answer, Shown};
use crate::Services;

const SUGGESTED_AT_ONCE: usize = 3;
const WAITS: &str = "Nothing has changed yet. The reader sees a card with what the helper does now, what it would do, and a \
Keep button. Only their own press on it changes the helper, not a yes to you. Say in a few words what would be different, \
and never that it is done.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WordAsked {
    place: String,
    value: String,
}

fn wrong(text: &str) -> Fail {
    Fail::Bad(Bad::Arguments(text.to_owned()))
}

pub(super) async fn helper_tool<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    name: &str,
    args: &Arguments<'_>,
) -> Result<Shown, Fail> {
    if name == "list_helpers" {
        return listed(api, grant).await.map(Shown::from);
    }
    let key = args.required("helper", 12)?;
    let id = grant.desk().known_helper(&key).map(str::to_owned);
    let id = id.ok_or_else(|| failure("helper_read_first"))?;
    if name == "describe_helper" {
        return described(api, grant, id).await.map(Shown::from);
    }
    suggested(api, grant, id, words_asked(args)?).await
}

fn words_asked(args: &Arguments<'_>) -> Result<Vec<HelperChange>, Fail> {
    let given = args.get("changes").map(Json::to_json).transpose();
    let given = given.map_err(|_| wrong("changes must be a list."))?.unwrap_or_default();
    let words: Vec<WordAsked> =
        serde_json::from_str(&given).map_err(|_| wrong("changes must be a list of places with their values."))?;
    if !(1..=WORDS_AT_ONCE).contains(&words.len()) {
        return Err(wrong("Give one to six changes."));
    }
    let change = |word: WordAsked| HelperChange {
        place: word.place,
        value: word.value,
    };
    Ok(words.into_iter().map(change).collect())
}

fn plain(mut told: Told, grant: &TurnGrant, id: &str) -> Told {
    told.insert("helper".to_owned(), grant.desk().helper(id).into());
    told
}

async fn listed<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant) -> Result<Answer, Fail> {
    let asking = by_an_agent(api, &grant.reader).await?;
    let all = api.db(move |store| store.read(|db| asking.listed::<S>(db))).await?;
    let count = i32::try_from(all.len()).unwrap_or(i32::MAX);
    let all: Vec<Told> = all.into_iter().map(|one| plain(one.told, grant, &one.id)).collect();
    Ok(Answer {
        json: json!({ "helpers": all, "untrusted": UNTRUSTED }).to_string(),
        count: Some(count),
        summary: many(count, "helper", "helpers"),
    })
}

async fn described<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, id: String) -> Result<Answer, Fail> {
    let asking = by_an_agent(api, &grant.reader).await?;
    let one = api
        .db(move |store| store.read(|db| asking.described::<S>(db, &id)))
        .await?;
    let mut told = plain(one.told, grant, &one.id);
    told.insert("untrusted".to_owned(), UNTRUSTED.into());
    Ok(Answer {
        json: Value::Object(told).to_string(),
        count: None,
        summary: one.name,
    })
}

fn before(messages: &[Message], role: Role) -> String {
    let found = messages.iter().rev().find(|message| message.role == role);
    found.map_or_default(acts::own_words)
}

async fn asked_for<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, names: &[String]) -> Result<(), Fail> {
    let not_asked = || failure("helper_not_asked");
    if let Some(live) = &grant.live {
        let said = live.pages.said().await;
        let asks = page_talk::asks_to_change_a_helper(&said.now, names)
            || page_talk::settles_a_helper(&said.before, &said.question, &said.now, names);
        return (asks && grant.live()).then_some(()).ok_or_else(not_asked);
    }
    if grant.spoken || grant.thread.is_none() {
        return Err(not_asked());
    }
    let messages = acts::messages(api, grant).await?;
    let at = messages.iter().rposition(|message| message.role == Role::Reader);
    let (earlier, newest) = at.and_then(|at| messages.split_at_checked(at)).ok_or_else(not_asked)?;
    let own = newest.first().filter(|message| message.id == grant.turn);
    let said = own.map(acts::own_words).ok_or_else(not_asked)?;
    let settles = || {
        let (asked, question) = (before(earlier, Role::Reader), before(earlier, Role::Assistant));
        page_talk::settles_a_helper(&asked, &question, &said, names)
    };
    let asks = page_talk::asks_to_change_a_helper(&said, names) || settles();
    (asks && grant.live()).then_some(()).ok_or_else(not_asked)
}

async fn suggested<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    id: String,
    changes: Vec<HelperChange>,
) -> Result<Shown, Fail> {
    let asking = by_an_agent(api, &grant.reader).await?;
    let (asking, names): (Asking, Vec<String>) = api
        .db(move |store| {
            let names = store.read(|db| asking.names::<S>(db))?;
            Ok((asking, names))
        })
        .await?;
    asked_for(api, grant, &names).await?;
    let helper = id.clone();
    let made = api
        .db(move |store| store.read(|db| asking.suggested::<S>(db, &helper, &changes)))
        .await?;
    if !grant.desk().proposes(&id, SUGGESTED_AT_ONCE) {
        return Err(failure("helper_suggestions"));
    }
    let told = json!({ "name": made.name, "now": made.now, "then": made.then, "kept": false, "note": WAITS });
    Ok(Shown {
        answer: Answer {
            json: told.to_string(),
            count: None,
            summary: "Waits for your Keep".to_owned(),
        },
        card: Some(Card {
            kind: HELPER_CHANGE,
            id,
            data: made.card,
        }),
    })
}
