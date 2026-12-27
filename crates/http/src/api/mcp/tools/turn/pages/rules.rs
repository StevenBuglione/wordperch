use serde::Deserialize;
use wordperch_contract::types::{NoteRule, NotebookWay};
use wordperch_notebook_api::{Applied, Eyes, Goal, Keeper, RuleWish, Tidied};

use super::*;

const SHOWN_ON: &str = "It is also on the page How your notes are kept, opened from Notes.";
const GUIDE: &str = "Ways of taking notes: \
Questions beside notes (Cornell notes) is good for remembering and for testing yourself: layout questions. \
Idea cards (Zettelkasten) is good for connecting ideas between books: layout cards, with one idea on each line and links between pages. \
A short gist is good for people with little time: a rule such as Keep every note to one short sentence. \
A reading journal is good for stories: a rule such as Start from what I felt or wondered. \
A commonplace book is good for people who love the words: a rule such as Keep the exact quote with every note. \
Following people is good for long novels: a rule such as Keep a page for each person and what changes about them. \
To help someone who doesn't know what they want: ask what they'd like their notes to do for them, one short question at a time, two or three at most. \
Suggest one way, say in a sentence why it fits, and name another only if they ask. Show it on one of their pages with try_note_rules, say what is different, and ask. \
Keep it only after a yes. If they name a way you don't know, look it up only if you can search the web here, and say where you found it. If you can't, say so and ask them how it works.";
const PLAIN_TERMS: &str = "A rule says how notes are written, and nothing else. One that asks for what comes later in a \
book, for a private book, for made-up quotes, for spending or for changing the reader's own words has no effect: say so kindly.";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tried {
    line: String,
    text: Option<String>,
    question: Option<String>,
    name: Option<String>,
}

impl Tried {
    fn numbered(self, own: &[String], block: &str) -> wordperch_store::Result<Value> {
        let at = own.iter().position(|own| own == block);
        let at = at.ok_or(Error::Failure("trial_line_not_its_own"))?;
        Ok(json!({
            "line": format!("b{}", at + 1),
            "text": self.text,
            "cue": self.question.unwrap_or_default(),
            "name": self.name.unwrap_or_default(),
        }))
    }
}

struct Heard {
    now: String,
    before: String,
    question: String,
    mark: String,
}

async fn heard<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant) -> Result<Option<Heard>, Fail> {
    if let Some(live) = &grant.live {
        let said = live.pages.said().await;
        let mark = format!("{}\n{}\n{}\n{}", grant.turn, said.before, said.question, said.now);
        return Ok(Some(Heard {
            mark: wordperch_crypto::tokens::turn_token_digest(&mark),
            now: said.now,
            before: said.before,
            question: said.question,
        }));
    }
    if grant.spoken || grant.thread.is_none() {
        return Ok(None);
    }
    let messages = acts::messages(api, grant).await?;
    let newest = messages.iter().rposition(|message| message.role == Role::Reader);
    let own = newest.and_then(|at| Some((messages.get(..at)?, messages.get(at)?)));
    let words = |message: Option<&Message>| message.map_or_default(acts::own_words);
    let heard = own.filter(|(_, own)| own.id == grant.turn).map(|(earlier, own)| Heard {
        now: acts::own_words(own),
        before: words(before(earlier, Role::Reader)),
        question: words(before(earlier, Role::Assistant)),
        mark: grant.turn.clone(),
    });
    Ok(heard)
}

fn origin(grant: &TurnGrant) -> fn(&str) -> Keeper<'_> {
    if grant.live.is_some() {
        |turn| Keeper::Talk { turn }
    } else {
        |turn| Keeper::Chat { turn }
    }
}

pub(super) async fn rule_tool<S: Services>(
    api: &Arc<Api<S>>,
    grant: &TurnGrant,
    name: &str,
    args: &Arguments<'_>,
) -> Result<Answer, Fail> {
    match name {
        "read_note_rules" => told(api, grant).await,
        "change_note_rules" => changed(api, grant, args).await,
        "try_note_rules" => tried(api, grant, args).await,
        _ => ended(api, grant, args).await,
    }
}

fn rule_json(grant: &TurnGrant, rule: &NoteRule) -> Value {
    let mut told = Told(Map::new());
    told.put("rule", grant.desk().rule(&rule.id));
    told.put("words", rule.words.clone());
    if rule.book.is_some() {
        let title = rule.book_title.clone().unwrap_or_else(|| "one book".to_owned());
        told.put("onlyIn", title);
    }
    if let Some(newer) = &rule.set_aside_by {
        told.put("setAsideFor", newer.words.clone());
        if let Some(book) = &newer.only_in {
            told.put("setAsideOnlyIn", book.clone());
        }
    }
    told.into()
}

fn rules_json(grant: &TurnGrant, way: &NotebookWay) -> Vec<Value> {
    way.rules.iter().map(|rule| rule_json(grant, rule)).collect()
}

fn page_json(grant: &TurnGrant, page: &NotePage) -> Value {
    seen(grant, page);
    let mut told = card_told(grant, &page.page);
    let lines = page.blocks.iter().filter(|block| !utf16::is_blank(&block.text));
    let lines: Vec<Value> = lines.map(|block| line_json(grant, page, block)).collect();
    told.put("lines", lines);
    told.into()
}

fn way_of<S: Services>(db: &Connection, reader: &str) -> wordperch_store::Result<NotebookWay> {
    S::Notebook::way::<Ports<S>>(db, reader, Eyes::Agent)
}

async fn told<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant) -> Result<Answer, Fail> {
    admitted(api, grant, grant.book.as_deref()).await?;
    let reader = grant.reader.clone();
    let way = api
        .db(move |store| {
            store.read(|db| {
                allowed::<S>(db, &reader, None)?;
                way_of::<S>(db, &reader)
            })
        })
        .await?;
    let mut told = Told(Map::new());
    told.put("layout", way.layout.clone());
    told.put("rules", rules_json(grant, &way));
    if let Some(page) = &way.page {
        told.put("pageToTryOn", page_json(grant, page));
    }
    if way.trial.is_some() {
        told.put("waitingForAYes", true);
    }
    told.put("guide", GUIDE);
    told.put("limits", PLAIN_TERMS);
    told.put("untrusted", UNTRUSTED);
    Ok(Answer {
        json: Value::from(told).to_string(),
        count: None,
        summary: "Read".to_owned(),
    })
}

fn rule_of(grant: &TurnGrant, key: &str) -> Result<String, Fail> {
    let desk = grant.desk();
    Ok(desk.known_rule(key).ok_or_else(|| failure(READ_FIRST))?.to_owned())
}

fn key_in(args: &Arguments<'_>, name: &str) -> Result<Option<String>, Fail> {
    Ok(args.string(name, 12)?.filter(|key| !utf16::is_blank(key)))
}

enum Rule {
    Add(RuleWish),
    Change(String, String, Option<bool>),
    Remove(String),
}

fn rule_asked(grant: &TurnGrant, args: &Arguments<'_>) -> Result<Rule, Fail> {
    let key = key_in(args, "rule")?.map(|key| rule_of(grant, &key)).transpose()?;
    let known = || key.clone().ok_or_else(|| wrong("rule is required for that."));
    let here = args.flag("only_this_book")?;
    if here == Some(true) && grant.book.is_none() {
        return Err(wrong("No book is open here, so a rule can't be only about this one."));
    }
    Ok(match args.required("do", 10)?.as_str() {
        "add" => Rule::Add(RuleWish {
            id: None,
            words: args.required("words", 240)?,
            book: grant.book.clone().filter(|_| here == Some(true)),
            by: NoteAuthor::Agent,
            instead_of: key_in(args, "instead_of")?
                .map(|key| rule_of(grant, &key))
                .transpose()?,
        }),
        "change" => Rule::Change(known()?, args.required("words", 240)?, here),
        "remove" => Rule::Remove(known()?),
        _ => return Err(wrong("do is add, change or remove.")),
    })
}

async fn changed<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, args: &Arguments<'_>) -> Result<Answer, Fail> {
    let asked = rule_asked(grant, args)?;
    let heard = heard(api, grant).await?;
    let asks = heard.is_some_and(|said| {
        page_talk::says_how_notes_are_kept(&said.now)
            || page_talk::settles_how_notes_are_kept(&said.before, &said.question, &said.now)
    });
    if !asks || !grant.live() {
        return Err(failure("notebook_rule_not_asked"));
    }
    admitted(api, grant, grant.book.as_deref()).await?;
    let (reader, open) = (grant.reader.clone(), grant.book.clone());
    let (way, rule) = api
        .db(move |store| {
            store.write(|tx| {
                allowed::<S>(tx, &reader, None)?;
                let rule = settled::<S>(tx, &reader, asked, open)?;
                Ok((way_of::<S>(tx, &reader)?, rule))
            })
        })
        .await?;
    let ours = rule.as_ref();
    let over = way.rules.iter().filter(|held| {
        let newer = held.set_aside_by.as_ref().map(|newer| &newer.rule);
        newer.is_some() && newer == ours
    });
    let over: Vec<Value> = over.map(|held| held.words.clone().into()).collect();
    let mut told = Told(Map::new());
    told.put("done", true);
    if !over.is_empty() {
        told.put("goesAgainst", over);
        told.put("followed", "The newer one. Tell the reader that.");
    }
    told.put("rules", rules_json(grant, &way));
    told.put("limits", PLAIN_TERMS);
    told.put("untrusted", UNTRUSTED);
    let page = way.page.iter().map(|page| (page.page.id.clone(), page.page.revision));
    api.pages_changed(&grant.reader, None, page.collect());
    Ok(Answer {
        json: Value::from(told).to_string(),
        count: None,
        summary: if ours.is_some() { "Kept" } else { "Removed" }.to_owned(),
    })
}

fn settled<S: Services>(
    tx: &Connection,
    reader: &str,
    asked: Rule,
    open: Option<String>,
) -> wordperch_store::Result<Option<String>> {
    let now = now_millis();
    match asked {
        Rule::Add(wish) => S::Notebook::add_rule::<Ports<S>>(tx, reader, &wish, now).map(Some),
        Rule::Remove(id) => S::Notebook::remove_rule(tx, reader, &id).map(|()| None),
        Rule::Change(id, words, here) => {
            let held = way_of::<S>(tx, reader)?.rules.into_iter().find(|rule| rule.id == id);
            let held = held.ok_or(Error::Failure("notebook_rule_not_found"))?;
            let wish = RuleWish {
                id: None,
                words,
                book: here.map_or(held.book, |here| open.filter(|_| here)),
                by: NoteAuthor::Agent,
                instead_of: None,
            };
            S::Notebook::change_rule::<Ports<S>>(tx, reader, &id, &wish, now)?;
            Ok(Some(id))
        }
    }
}

fn goal(grant: &TurnGrant, args: &Arguments<'_>) -> Result<Goal, Fail> {
    let rule = key_in(args, "rule")?.map(|key| rule_of(grant, &key)).transpose()?;
    match (
        rule,
        args.string("layout", 20)?.filter(|layout| !utf16::is_blank(layout)),
    ) {
        (Some(rule), None) => Ok(Goal::Rule(rule)),
        (None, Some(layout)) => Ok(Goal::Layout(layout)),
        _ => Err(wrong("Give either a rule or a layout, not both.")),
    }
}

async fn tried<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, args: &Arguments<'_>) -> Result<Answer, Fail> {
    let goal = goal(grant, args)?;
    let page = asked_for(grant, args)?;
    let given = match args.get("lines") {
        Some(_) => list::<Tried>(args, "lines")?,
        None => Vec::new(),
    };
    let lines = given
        .into_iter()
        .map(|given| Ok((line_of(grant, &page, Some(&given.line))?, given)))
        .collect::<Result<Vec<_>, Fail>>()?;
    let heard = heard(api, grant).await?;
    let mark = heard.map_or_else(|| grant.turn.clone(), |heard| heard.mark);
    admitted(api, grant, grant.book.as_deref()).await?;
    let (reader, operation) = (grant.reader.clone(), uuid()?);
    let way = api
        .db(move |store| {
            store.write(|tx| {
                allowed::<S>(tx, &reader, None)?;
                let trying = S::Notebook::trying::<Ports<S>>(tx, &reader, &page, &goal, &operation).map_err(hidden)?;
                let own = S::Notebook::trial_lines(&trying);
                let answer = lines.into_iter().map(|(block, given)| given.numbered(&own, &block));
                let answer = answer.collect::<wordperch_store::Result<Vec<_>>>()?;
                let judged = S::Notebook::judged_trial(&trying, &json!({ "lines": answer }));
                let judged = judged.map_err(Error::Failure)?;
                let now = now_millis();
                match S::Notebook::save_trial::<Ports<S>>(tx, &reader, &trying, &judged, Some(&mark), now)? {
                    Tidied::Refused(code) => Err(hidden(Error::Failure(code))),
                    Tidied::Shown | Tidied::Applied(_) => way_of::<S>(tx, &reader),
                }
            })
        })
        .await?;
    let (Some(page), Some(trial)) = (way.page, way.trial) else {
        return Err(failure(NO_PAGE));
    };
    api.pages_changed(&grant.reader, None, vec![(page.page.id.clone(), page.page.revision)]);
    let mut told = card_told(grant, &page.page);
    told.put("changedNothingYet", true);
    told.put("different", trial.changes);
    let after = trial.blocks.iter().filter(|block| !utf16::is_blank(&block.text));
    let after = after.map(|block| {
        let mut line = json!({"text": block.text});
        for (field, said) in [("cue", "question"), ("name", "name")] {
            let value = block.fields.as_ref().and_then(|fields| fields.get(field));
            if let (Some(value), Some(line)) = (value, line.as_object_mut()) {
                line.insert(said.to_owned(), value.clone());
            }
        }
        line
    });
    told.put("wouldRead", after.collect::<Vec<_>>());
    told.put("where", SHOWN_ON);
    told.put("untrusted", UNTRUSTED);
    Ok(Answer {
        json: Value::from(told).to_string(),
        count: None,
        summary: "Nothing is changed yet".to_owned(),
    })
}

async fn ended<S: Services>(api: &Arc<Api<S>>, grant: &TurnGrant, args: &Arguments<'_>) -> Result<Answer, Fail> {
    let keep = args.flag("keep")?.ok_or_else(|| wrong("keep is required."))?;
    let heard = heard(api, grant).await?;
    let agreed = heard.filter(|said| !keep || page_talk::says_yes(&said.question, &said.now));
    let Some(heard) = agreed.filter(|_| grant.live()) else {
        return Err(failure("notebook_not_seen_yet"));
    };
    admitted(api, grant, grant.book.as_deref()).await?;
    let (reader, by) = (grant.reader.clone(), origin(grant));
    let (applied, layout, page): (Option<Applied>, String, Option<NotePage>) = api
        .db(move |store| {
            store.write(|tx| {
                allowed::<S>(tx, &reader, None)?;
                let applied = if keep {
                    S::Notebook::keep_trial::<Ports<S>>(tx, &reader, by(&heard.mark), now_millis())?
                } else {
                    S::Notebook::leave_trial(tx, &reader)?;
                    None
                };
                let way = way_of::<S>(tx, &reader)?;
                Ok((applied, way.layout, way.page))
            })
        })
        .await?;
    let change = applied.map(|applied| applied.change);
    let pages = match &change {
        Some(change) => change.pages.iter().map(|at| (at.page.clone(), at.revision)).collect(),
        None => page
            .iter()
            .map(|page| (page.page.id.clone(), page.page.revision))
            .collect(),
    };
    api.pages_changed(&grant.reader, change.as_ref().map(|change| change.id.as_str()), pages);
    let mut told = Told(Map::new());
    told.put("done", true);
    told.put("kept", keep);
    told.put("layout", layout);
    told.put("pageChanged", change.is_some());
    if change.is_some() {
        told.put("undo", "undo_page_change puts the page back.");
    }
    Ok(Answer {
        json: Value::from(told).to_string(),
        count: None,
        summary: if keep { "Kept" } else { "Left as it was" }.to_owned(),
    })
}
