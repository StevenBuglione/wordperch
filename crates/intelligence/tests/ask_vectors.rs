#![expect(clippy::unwrap_used, reason = "a vector that doesn't parse fails the test")]

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use wordperch_core::reading::units;
use wordperch_intelligence::assistant::answers::{ask_parts, word_parts};
use wordperch_intelligence::rules::ask::{
    self, AskAnswer, Asked, Draft, Layout, Prose, ask_passages, ask_position, ask_subjects, ask_terms, built_parts,
    name_stats, plan_passages, plan_reading,
};
use wordperch_intelligence::rules::scope::{Note, Passage, Scope};
use wordperch_intelligence::rules::words::{Dictionary, Lookup, WordDraft, WordInput, WordLocation, WordLookup};
use wordperch_intelligence::rules::xray::xray_person;
use wordperch_intelligence::tasks::wire::{Mode, Wire};
use wordperch_intelligence::threads::Answer;

fn vectors() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/assistant/ask.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn int(v: &Value) -> i32 {
    i32::try_from(v.as_i64().unwrap()).unwrap()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}

fn scope_of(v: &Value) -> Scope {
    Scope {
        up_to: v["upTo"].as_i64().map(|u| i32::try_from(u).unwrap()),
        numbered: true,
        passages: v["passages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Passage {
                chapter: int(&p["chapter"]),
                href: text(&p["href"]),
                start: int(&p["start"]),
                end: int(&p["end"]),
                text: units(p["text"].as_str().unwrap()),
            })
            .collect(),
        notes: v["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| Note {
                id: text(&n["id"]),
                href: text(&n["href"]),
                start: int(&n["start"]),
                end: int(&n["end"]),
                quote: text(&n["quote"]),
                body: text(&n["body"]),
                chapter: n["chapter"].as_i64().map(|c| i32::try_from(c).unwrap()),
                placement: n["placement"].as_str().map(str::to_owned),
            })
            .collect(),
    }
}

fn digest(value: &Value) -> String {
    let compact = serde_json::to_string(value).unwrap();
    let hash = Sha256::digest(compact.as_bytes());
    let hex: Vec<String> = hash.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{}", hex.concat())
}

fn without_codes(got: &Value) -> Value {
    let kept = |(key, value): (&String, &Value)| {
        let said = match key.as_str() {
            "defineCode" => "defineReason",
            "translateCode" => "translateReason",
            _ => return Some((key.clone(), without_codes(value))),
        };
        assert!(got[said].is_string(), "{key} comes with {said}");
        None
    };
    match got {
        Value::Object(all) => Value::Object(all.iter().filter_map(kept).collect()),
        Value::Array(all) => all.iter().map(without_codes).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => got.clone(),
    }
}

fn check(got: &Value, expected: &Value, what: &str) {
    let got = &without_codes(got);
    match expected.as_str().filter(|s| s.starts_with("sha256:")) {
        Some(d) => assert_eq!(digest(got), d, "{what}: got {got}"),
        None => assert_eq!(got, expected, "{what}"),
    }
}

fn thread(answer: &Answer) -> Value {
    json!({
        "parts": answer.parts.iter().map(|p| p.wire(Mode::Lean)).collect::<Vec<_>>(),
        "upTo": answer.scope.as_ref().and_then(|s| s.up_to_chapter),
        "line": answer.line,
    })
}

fn answer(result: Result<AskAnswer, String>) -> Value {
    match result {
        Ok(a) => json!({
            "answer": serde_json::to_value(&a).unwrap(),
            "prose": a.prose,
            "reasoning": a.reasoning,
            "thread": digest(&thread(&ask_parts(&a))),
        }),
        Err(reason) => json!({ "failure": reason }),
    }
}

fn drafted(v: &Value) -> Draft {
    let written = v["openUi"].as_str();
    Draft {
        layout: Layout::ALL
            .into_iter()
            .find(|layout| Some(layout.text_for_older_apps()) == written),
        ..serde_json::from_value(v.clone()).unwrap()
    }
}

fn finished(asked: &Asked, draft: Result<Option<Draft>, String>, strict: bool) -> Result<AskAnswer, String> {
    match asked {
        Asked::Done(a) => Ok(a.as_ref().clone()),
        Asked::Pending(p) => p.as_ref().clone().finish(draft, strict),
    }
}

fn brief(asked: &Asked) -> Value {
    match asked {
        Asked::Done(_) => Value::Null,
        Asked::Pending(p) => {
            json!({"question": p.brief.question, "previous": p.brief.previous, "excerpts": p.brief.excerpts})
        }
    }
}

fn plan_vector(scope: &Scope, q: &str) -> Value {
    plan_reading(scope, q).map_or(Value::Null, |p| {
        json!({
            "intent": p.intent.name(), "subject": p.subject, "chapters": p.chapters, "ahead": p.ahead, "label": p.label(true),
            "passages": plan_passages(scope, &p, q, 8),
        })
    })
}

fn check_question(scope: &Scope, v: &Value, at: &str) {
    let q = v["question"].as_str().unwrap();
    let previous = v["previous"].as_str();
    let what = |field: &str| format!("{at} {q:?} {field}");
    assert_eq!(json!(ask_subjects(q)), v["subjects"], "{}", what("subjects"));
    assert_eq!(json!(ask_terms(q)), v["terms"], "{}", what("terms"));
    let position = scope
        .up_to
        .and_then(|u| ask_position(wordperch_core::utf16::trim(q), u));
    let position = position.map_or(
        Value::Null,
        |p| json!({"chapters": p.chapters, "ahead": p.ahead, "label": p.label(true)}),
    );
    assert_eq!(position, v["position"], "{}", what("position"));
    assert_eq!(plan_vector(scope, q), v["plan"], "{}", what("plan"));
    assert_eq!(
        json!(ask_passages(scope, q, 8, None)),
        v["passages"],
        "{}",
        what("passages")
    );
    assert_eq!(
        serde_json::to_value(built_parts(q, scope)).unwrap(),
        v["parts"],
        "{}",
        what("parts")
    );
    let asked = ask::ask(scope, q, previous);
    let plain = match &asked {
        Asked::Done(a) => Ok(a.as_ref().clone()),
        Asked::Pending(p) => Ok(p.as_ref().clone().without_model()),
    };
    check(&answer(plain), &v["plain"], &what("plain"));
    check(
        &answer(finished(&asked, Ok(None), false)),
        &v["unwritten"],
        &what("unwritten"),
    );
    assert_eq!(brief(&asked), v["brief"], "{}", what("brief"));
    for (n, d) in v["drafts"].as_array().unwrap().iter().enumerate() {
        let draft = drafted(&d["draft"]);
        check(
            &answer(finished(&asked, Ok(Some(draft.clone())), false)),
            &d["answer"],
            &what(&format!("draft {n}")),
        );
        check(
            &answer(finished(&asked, Ok(Some(draft)), true)),
            &d["strict"],
            &what(&format!("strict {n}")),
        );
    }
    check(
        &answer(finished(&asked, Err("openrouter_failed".into()), true)),
        &v["failing"],
        &what("failing"),
    );
    for (n, p) in v["prose"].as_array().unwrap().iter().enumerate() {
        let reply = Prose {
            text: text(&p["text"]),
            reasoning: text(&p["reasoning"]),
        };
        let (got, sent) = match &asked {
            Asked::Done(a) => (Ok(a.as_ref().clone()), Value::Null),
            Asked::Pending(pending) => (pending.as_ref().clone().prose(Ok(reply)), json!(pending.brief.excerpts)),
        };
        check(&answer(got), &p["answer"], &what(&format!("prose {n}")));
        check(&sent, &p["brief"], &what(&format!("prose {n} brief")));
    }
}

fn check_note(scope: &Scope, v: &Value, at: &str) {
    let id = v["id"].as_str().unwrap();
    let asked = ask::explain_note(scope, id, "Explain this passage");
    let what = |field: &str| format!("{at} note {id} {field}");
    let plain = match &asked {
        Asked::Done(a) => Ok(a.as_ref().clone()),
        Asked::Pending(p) => Ok(p.as_ref().clone().without_model()),
    };
    check(&answer(plain), &v["plain"], &what("plain"));
    check(
        &answer(finished(&asked, Ok(None), false)),
        &v["unwritten"],
        &what("unwritten"),
    );
    let excerpts = match &asked {
        Asked::Pending(p) => json!(p.brief.excerpts),
        Asked::Done(_) => Value::Null,
    };
    assert_eq!(excerpts, v["brief"], "{}", what("brief"));
    if let Some(d) = v.get("draft") {
        let draft = drafted(d);
        check(
            &answer(finished(&asked, Ok(Some(draft)), false)),
            &v["written"],
            &what("written"),
        );
    }
}

fn lookup(result: Result<WordLookup, String>) -> Value {
    match result {
        Ok(w) => {
            json!({ "lookup": serde_json::to_value(&w).unwrap(), "thread": digest(&without_codes(&thread(&word_parts(&w)))) })
        }
        Err(reason) => json!({ "failure": reason }),
    }
}

type Model<'a> = dyn FnMut(&str, &str, Option<&str>) -> Result<WordDraft, String> + 'a;

fn look_up(
    scope: &Scope,
    input: &WordInput,
    dictionary: Option<&Dictionary>,
    model: Option<&mut Model<'_>>,
) -> Result<WordLookup, String> {
    let has = model.is_some();
    let mut l = Lookup::start(scope, Some("edition"), input, dictionary, has).map_err(str::to_owned)?;
    let Some(model) = model else {
        l.translate(false);
        return Ok(l.out);
    };
    if let Some((w, s)) = l.define().map(|(w, s)| (w.to_owned(), s.to_owned())) {
        let reply = model(&w, &s, None);
        l.defined(reply)?;
    }
    if let Some((w, s, language)) = l.translate(true) {
        let reply = model(&w, &s, Some(language));
        l.translated(reply)?;
    }
    Ok(l.out)
}

fn input_of(v: &Value) -> WordInput {
    WordInput {
        word: text(&v["word"]),
        sentence: v["sentence"].as_str().map(str::to_owned),
        translate_to: v["translateTo"].as_str().map(str::to_owned),
        define: v["define"].as_bool().unwrap(),
        location: v["location"].as_object().map(|l| WordLocation {
            edition: text(&l["edition"]),
            href: text(&l["href"]),
            start: int(&l["start"]),
            end: int(&l["end"]),
        }),
    }
}

fn failing(reason: &'static str) -> impl FnMut(&str, &str, Option<&str>) -> Result<WordDraft, String> {
    move |_, _, _| Err(reason.to_owned())
}

fn check_word(scope: &Scope, v: &Value, n: usize, dictionary: &Dictionary, at: &str) {
    let input = input_of(&v["request"]);
    let what = |field: &str| format!("{at} word {} {field}", v["request"]);
    check(&lookup(look_up(scope, &input, None, None)), &v["plain"], &what("plain"));
    check(
        &lookup(look_up(scope, &input, Some(dictionary), None)),
        &v["dictionary"],
        &what("dictionary"),
    );
    let mut asked: Vec<Value> = Vec::new();
    let mut model = |word: &str, sentence: &str, language: Option<&str>| {
        asked.push(json!({"word": word, "sentence": sentence, "language": language}));
        Ok(WordDraft {
            part_of_speech: "  Noun ".into(),
            definition: "  A  thing\tin a book, said \"plainly\".  ".into(),
            translation: if language.is_none() {
                String::new()
            } else {
                format!("chose-{word}")
            },
            sentence: "Une phrase.".into(),
        })
    };
    let dict = n.is_multiple_of(3).then_some(dictionary);
    check(
        &lookup(look_up(scope, &input, dict, Some(&mut model))),
        &v["model"],
        &what("model"),
    );
    assert_eq!(json!(asked), v["asked"], "{}", what("asked"));
    for (field, reason) in [
        ("busy", "local_provider_busy"),
        ("down", "openrouter_unavailable"),
        ("stopped", "ai_task_stopped"),
    ] {
        check(
            &lookup(look_up(scope, &input, None, Some(&mut failing(reason)))),
            &v[field],
            &what(field),
        );
    }
    let mut empty = |_: &str, _: &str, _: Option<&str>| Ok(WordDraft::default());
    check(
        &lookup(look_up(scope, &input, None, Some(&mut empty))),
        &v["empty"],
        &what("empty"),
    );
}

#[test]
fn ask_word_and_people_answer_as_the_vectors_say() {
    let vectors = vectors();
    let dictionary = Dictionary::new(HashMap::from([
        (
            "lantern".to_owned(),
            ("noun".to_owned(), "A lamp with a case.".to_owned()),
        ),
        ("glow".to_owned(), (String::new(), "To shine.".to_owned())),
        (
            "harbour".to_owned(),
            ("noun".to_owned(), "A sheltered place for ships.".to_owned()),
        ),
    ]));
    for (b, book) in vectors["books"].as_array().unwrap().iter().enumerate() {
        let scope = scope_of(&book["scope"]);
        let at = format!("book {b}");
        for q in book["questions"].as_array().unwrap() {
            check_question(&scope, q, &at);
        }
        for note in book["notes"].as_array().unwrap() {
            check_note(&scope, note, &at);
        }
        let mut n = 0;
        let mut last: Option<String> = None;
        for w in book["words"].as_array().unwrap() {
            let word = text(&w["request"]["word"]);
            if last.as_ref().is_some_and(|l| *l != word) {
                n += 1;
            }
            last = Some(word);
            check_word(&scope, w, n, &dictionary, &at);
        }
        for p in book["people"].as_array().unwrap() {
            let mut person = serde_json::to_value(xray_person(&scope, p["name"].as_str().unwrap())).unwrap();
            person["about"] = Value::Null;
            person["offer"] = Value::Null;
            assert_eq!(person, p["person"], "{at} person {}", p["name"]);
        }
        drop(name_stats(&scope));
    }
}

fn quality() -> Vec<Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/assistant/ask-quality.json");
    let pack: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    pack.pointer("/cases").and_then(Value::as_array).unwrap().clone()
}

fn chapters_of(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .collect()
}

struct Shown {
    words: String,
    cited: Vec<i64>,
}

fn shown(answer: &AskAnswer) -> Shown {
    let parts: Vec<Value> = ask_parts(answer)
        .parts
        .iter()
        .map(|part| part.wire(Mode::Lean))
        .collect();
    let of = |kind: &'static str| parts.iter().filter(move |part| part["type"] == kind);
    let words: Vec<&str> = of("text").filter_map(|part| part["text"].as_str()).collect();
    Shown {
        words: words.join("\n"),
        cited: of("citation").filter_map(|part| part["chapter"].as_i64()).collect(),
    }
}

fn judged(case: &Value, asked: &Asked) {
    let name = case["question"].as_str().unwrap();
    let answer = match asked {
        Asked::Done(answer) => answer.as_ref().clone(),
        Asked::Pending(pending) => pending.as_ref().clone().without_model(),
    };
    let Shown { words, cited } = shown(&answer);
    let allowed = chapters_of(&case["allowed"]);
    assert!(
        !words.trim().is_empty() && !words.trim().eq_ignore_ascii_case(name),
        "{name}: {words}"
    );
    assert!(
        cited.iter().all(|chapter| allowed.contains(chapter)),
        "{name}: {cited:?}"
    );
    for chapter in chapters_of(&case["cites"]) {
        assert!(cited.contains(&chapter), "{name}: {chapter} in {cited:?}");
    }
    let mentions: Vec<&str> = case["mentions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let whole = format!("{words}\n{}", serde_json::to_string(&answer).unwrap()).replace(name, "");
    assert!(
        mentions.is_empty() || mentions.iter().any(|word| whole.contains(word)),
        "{name}: {whole}"
    );
    if let Some(least) = case["citesAtLeast"].as_u64() {
        assert!(u64::try_from(cited.len()).unwrap() >= least, "{name}: {cited:?}");
        assert!(
            cited.iter().min() <= case["earliestBy"].as_i64().as_ref(),
            "{name}: {cited:?}"
        );
        assert!(
            cited.iter().max() >= case["latestFrom"].as_i64().as_ref(),
            "{name}: {cited:?}"
        );
    }
    if let Some(ahead) = case["ahead"].as_i64() {
        assert!(words.contains(&ahead.to_string()), "{name}: {words}");
    }
}

#[test]
fn a_model_without_tools_reads_the_right_chapters_and_answers_in_words() {
    let all = vectors();
    let scope = scope_of(&all["books"][0]["scope"]);
    let cases = quality();
    assert_eq!(cases.len(), 9);
    for case in cases {
        let question = case["question"].as_str().unwrap();
        judged(&case, &ask::ask(&scope, question, None));
    }
}
