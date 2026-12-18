//! One tool-free task as a single structured completion (Kotlin `RouterFormat`, #172, #183): the JSON schema
//! OpenRouter is asked to follow, what the model is told, the most it may write, and how its reply becomes a
//! [`Draft`]. Passages are numbered from 1 in the prompt and from 0 in a draft. A reply that doesn't fit is `None`,
//! never repaired.

use serde_json::{Map, Value, json};
use wordperch_domain::kotlin;

use super::task::{Citation, Draft, StudyItem, StudySpec, TaskRequest};

/// A single draft's budget, and the least output an endpoint must allow.
pub const SINGLE: i64 = 600;
/// The most a prose answer may say, in characters.
pub const PROSE_CHARS: usize = 6000;
const TEXT: usize = 1200;
const QUOTE: usize = 600;
const LINE: usize = 300;

type Parse = Box<dyn Fn(&Map<String, Value>) -> Option<Draft> + Send + Sync>;

/// One task's format.
pub struct RouterFormat {
    pub name: &'static str,
    /// The most output tokens the task may use: its `max_tokens`, and the bound on its price.
    pub budget: i64,
    pub instruction: String,
    /// What follows the numbered passages in the reader's message: the question, word or subject.
    pub ask: Option<String>,
    /// The JSON schema the reply follows, or `None` for a prose answer, which is plain text.
    pub schema: Option<Value>,
    parse: Parse,
}

impl std::fmt::Debug for RouterFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RouterFormat({})", self.name)
    }
}

/// The lenses an Explain study set may take (Kotlin `assistant.lenses`).
const LENSES: [(&str, &str); 7] = [
    (
        "meaning",
        "Explain what the selected words mean and why they matter here.",
    ),
    ("simple", "Restate the idea in the simplest possible words."),
    (
        "context",
        "Explain how this echoes the earlier evidence and what has changed.",
    ),
    (
        "people",
        "Identify the people or factions and explain their motivations using only what is explicit.",
    ),
    (
        "reason",
        "Show the argument step by step. Distinguish a cause from a consequence.",
    ),
    (
        "analogy",
        "Illuminate the comparison, imagery or metaphor using an analogy rooted in these details.",
    ),
    ("terms", "Explain the key terms in their local context."),
];

fn lens(name: Option<&str>) -> &'static str {
    let find = |n: &str| LENSES.iter().find(|(k, _)| *k == n).map(|(_, v)| *v);
    name.and_then(find).unwrap_or(LENSES[0].1)
}

impl RouterFormat {
    /// A prose answer (#215): plain Markdown, no schema.
    pub fn prose(&self) -> bool {
        self.schema.is_none()
    }

    /// The reply as a draft, or `None` when it doesn't fit.
    pub fn draft(&self, content: &str, reasoning: &str) -> Option<Draft> {
        let Some(schema) = &self.schema else {
            let text = kotlin::trim(content);
            return (!text.is_empty() && kotlin::utf16_len(text) <= PROSE_CHARS).then(|| Draft::Prose {
                text: text.to_owned(),
                reasoning: reasoning.to_owned(),
            });
        };
        let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(content) else {
            return None;
        };
        let properties = schema["properties"].as_object()?;
        let same = fields.len() == properties.len() && fields.keys().all(|k| properties.contains_key(k));
        if !same {
            return None;
        }
        (self.parse)(&fields)
    }

    /// The format for `request`, or `None` when OpenRouter doesn't serve it.
    pub fn of(request: &TaskRequest) -> Option<Self> {
        let n = request.passages.len();
        if let Some(study) = &request.study {
            return if study.mode == request.task {
                study_set(study, n)
            } else {
                None
            };
        }
        let given = |v: &Option<String>| v.as_deref().filter(|s| !kotlin::is_blank(s)).map(str::to_owned);
        match request.task.as_str() {
            "explain" => Some(single(
                "explanation",
                "meaning",
                "evidence",
                "For meaning, explain in one or two plain sentences what the passage says. For evidence, copy the exact \
                 words from one passage that support it, character for character.",
                |meaning, evidence| Draft::Explanation { meaning, evidence },
            )),
            "quiz" => Some(single(
                "question",
                "question",
                "quote",
                "For question, ask one short question that the passages answer. For quote, copy the exact words from one \
                 passage that answer it, character for character.",
                |question, quote| Draft::Question { question, quote },
            )),
            "recap" => Some(single(
                "summary",
                "summary",
                "quote",
                "For summary, recap the passages in two to four plain sentences, in order. For quote, copy the exact words \
                 from one passage that anchor the recap, character for character.",
                |summary, quote| Draft::Summary { summary, quote },
            )),
            "ask" => given(&request.question).map(|_| {
                if request.prose {
                    prose(request)
                } else {
                    answer(request, n)
                }
            }),
            "xray" => given(&request.subject).map(|s| entity(&s, n)),
            "word" => given(&request.word).map(|w| word(request, &w)),
            _ => None,
        }
    }
}

/// A string field trimmed, at most `max` characters.
fn text(fields: &Map<String, Value>, name: &str, max: usize) -> Option<String> {
    let value = kotlin::trim(fields.get(name)?.as_str()?);
    (kotlin::utf16_len(value) <= max).then(|| value.to_owned())
}

/// Up to three short lines; any that isn't a string or is too long refuses the whole list.
fn lines(fields: &Map<String, Value>, name: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for item in fields.get(name)?.as_array()? {
        let line = kotlin::trim(item.as_str()?);
        if kotlin::utf16_len(line) > LINE {
            return None;
        }
        out.push(line.to_owned());
    }
    Some(out.into_iter().filter(|l| !l.is_empty()).take(3).collect())
}

/// A primitive's content as Kotlin's `toIntOrNull` reads it.
fn int(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(n) => n.to_string().parse::<i32>().ok().map(i64::from),
        Value::String(s) => s.parse::<i32>().ok().map(i64::from),
        _ => None,
    }
}

fn citations(fields: &Map<String, Value>, name: &str, n: usize) -> Option<Vec<Citation>> {
    let mut out: Vec<Citation> = Vec::new();
    for item in fields.get(name)?.as_array()? {
        let c = item.as_object()?;
        let index = int(c.get("passage"))? - 1;
        if !usize::try_from(index).is_ok_and(|i| i < n) {
            return None;
        }
        let label = text(c, "label", 80).filter(|l| !l.is_empty())?;
        if !out.iter().any(|o| o.passage == index) {
            out.push(Citation { passage: index, label });
        }
    }
    Some(out)
}

fn string() -> Value {
    json!({"type": "string"})
}

fn passage(numbers: impl Iterator<Item = usize>) -> Value {
    json!({"type": "integer", "enum": numbers.collect::<Vec<_>>()})
}

fn citation(n: usize) -> Value {
    object_of(&[("passage", passage(1..=n)), ("label", string())])
}

fn many(items: &Value) -> Value {
    json!({"type": "array", "items": items})
}

/// A strict object: every field required and nothing else allowed, as structured outputs need.
fn object_of(fields: &[(&str, Value)]) -> Value {
    let properties: Map<String, Value> = fields.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect();
    let required: Vec<&str> = fields.iter().map(|(k, _)| *k).collect();
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

fn single(
    name: &'static str,
    first: &'static str,
    quote: &'static str,
    instruction: &str,
    make: fn(String, String) -> Draft,
) -> RouterFormat {
    RouterFormat {
        name,
        budget: SINGLE,
        instruction: instruction.to_owned(),
        ask: None,
        schema: Some(object_of(&[(first, string()), (quote, string())])),
        parse: Box::new(move |fields| {
            let t = text(fields, first, TEXT)?;
            let q = text(fields, quote, QUOTE)?;
            (!t.is_empty() && !q.is_empty()).then(|| make(t, q))
        }),
    }
}

fn question(request: &TaskRequest) -> String {
    let mut out = String::new();
    if let Some(previous) = request.previous.as_deref().filter(|p| !kotlin::is_blank(p)) {
        out.push_str("Earlier question: ");
        out.push_str(previous);
        out.push('\n');
    }
    out.push_str("Question: ");
    out.push_str(request.question.as_deref().unwrap_or("null"));
    out
}

fn answer(request: &TaskRequest, n: usize) -> RouterFormat {
    RouterFormat {
        name: "answer",
        budget: 900,
        instruction:
            "Answer the reader's question from the passages only. For title, name what the question is about, \
            as the passages write it. For subtitle, say who or what it is in a few words. For facts, give up to three \
            short plain facts. For because, answer directly in one or two sentences. For citations, list each passage \
            the answer comes from, by its number, with a two to five word label. For followUps, suggest up to three \
            short questions the reader might ask next. If the passages don't answer it, say so in because."
                .to_owned(),
        ask: Some(question(request)),
        schema: Some(object_of(&[
            ("title", string()),
            ("subtitle", string()),
            ("facts", many(&string())),
            ("because", string()),
            ("citations", many(&citation(n))),
            ("followUps", many(&string())),
        ])),
        parse: Box::new(move |fields| {
            let title = text(fields, "title", LINE).filter(|t| !t.is_empty())?;
            let because = text(fields, "because", TEXT).filter(|t| !t.is_empty())?;
            Some(Draft::Answer {
                title,
                subtitle: text(fields, "subtitle", LINE)?,
                facts: lines(fields, "facts")?,
                because,
                citations: citations(fields, "citations", n)?,
                follow_ups: lines(fields, "followUps")?,
                form: None,
            })
        }),
    }
}

/// Ask in prose, for a conversation (#215): passages are cited with their numbers in brackets.
fn prose(request: &TaskRequest) -> RouterFormat {
    RouterFormat {
        name: "prose",
        budget: 1600,
        instruction: "Answer the reader's question from the passages only, in plain prose. Be direct: start with the \
            answer, in a few short paragraphs at most. You may use Markdown lists and bold. After each claim, cite the \
            passage it comes from by its number in brackets, such as [2]. If the passages don't answer it, say so in \
            one sentence. Never repeat the question."
            .to_owned(),
        ask: Some(question(request)),
        schema: None,
        parse: Box::new(|_| None),
    }
}

fn entity(subject: &str, n: usize) -> RouterFormat {
    let wanted = kotlin::trim(subject).to_owned();
    RouterFormat {
        name: "entity",
        budget: 800,
        instruction: format!(
            "Describe one person or place from the passages only. For name, copy \"{subject}\" exactly. For role, say \
             who or what it is in a few words. For description, write one or two sentences. For facts, give up to three \
             short plain facts. For citations, list each passage it comes from, by its number, with a two to five word \
             label."
        ),
        ask: Some(format!("Subject: {subject}")),
        schema: Some(object_of(&[
            ("name", string()),
            ("role", string()),
            ("description", string()),
            ("facts", many(&string())),
            ("citations", many(&citation(n))),
        ])),
        parse: Box::new(move |fields| {
            let name = text(fields, "name", LINE).filter(|t| *t == wanted)?;
            let description = text(fields, "description", TEXT).filter(|t| !t.is_empty())?;
            Some(Draft::Entity {
                name,
                role: text(fields, "role", LINE)?,
                description,
                facts: lines(fields, "facts")?,
                citations: citations(fields, "citations", n)?,
            })
        }),
    }
}

fn word(request: &TaskRequest, word: &str) -> RouterFormat {
    let target = request
        .translate_to
        .as_deref()
        .filter(|t| !kotlin::is_blank(t))
        .map(str::to_owned);
    let tail = match &target {
        None => "Leave translation and sentence empty.".to_owned(),
        Some(t) => format!(
            "For translation, translate the word into {t}. For sentence, translate the whole sentence into {t}."
        ),
    };
    let ask = match &target {
        None => format!("Word: {word}"),
        Some(t) => format!("Word: {word}\nTranslate into: {t}"),
    };
    RouterFormat {
        name: "definition",
        budget: SINGLE,
        instruction: format!(
            "The only passage is the sentence the reader's word sits in. For partOfSpeech, give its grammatical role in \
             that sentence, such as noun. For definition, say what it means there in one plain sentence. {tail}"
        ),
        ask: Some(ask),
        schema: Some(object_of(&[
            ("partOfSpeech", string()),
            ("definition", string()),
            ("translation", string()),
            ("sentence", string()),
        ])),
        parse: Box::new(move |fields| {
            let definition = text(fields, "definition", TEXT).filter(|t| !t.is_empty())?;
            let translation = text(fields, "translation", LINE)?;
            let sentence = text(fields, "sentence", TEXT)?;
            if target.is_some() && translation.is_empty() {
                return None;
            }
            let translated = target.is_some();
            Some(Draft::Definition {
                part_of_speech: text(fields, "partOfSpeech", 40)?,
                definition,
                translation: if translated { translation } else { String::new() },
                sentence: if translated { sentence } else { String::new() },
            })
        }),
    }
}

/// Kinds a study item may take, per mode, as the study page shows them.
fn kinds(mode: &str) -> Option<&'static [&'static str]> {
    match mode {
        "explain" => Some(&["Meaning", "Definition", "Motivation", "Context", "Analogy", "Reasoning"]),
        "quiz" => Some(&["Context", "Motivation", "Reasoning"]),
        "recap" => Some(&["Recap", "TurningPoint", "Context", "Motivation"]),
        _ => None,
    }
}

fn study_task(spec: &StudySpec, n: usize, limit: i64) -> String {
    match spec.mode.as_str() {
        "explain" => format!(
            "Focus on passage {n}; earlier passages are context. {} Give up to {limit} items, each citing passage {n}. \
             For point, write one plain sentence. For prompt, ask a short question the point answers. For quote, copy \
             the exact words of passage {n} that support it.",
            lens(spec.lens.as_deref())
        ),
        "quiz" => {
            let focus = if spec.focus.is_empty() {
                String::new()
            } else {
                format!(" Revisit these skills where they fit: {}.", spec.focus.join(", "))
            };
            format!(
                "Ask up to {limit} distinct who, what, where or when questions, one per passage where you can. Each \
                 answer must be stated in its passage. For prompt, write the question. For point, write a short model \
                 answer. For quote, copy the exact words of that passage that answer it.{focus}"
            )
        }
        _ => format!(
            "Recap what happened in order, in up to {limit} items. Cover distinct events and include where the reader \
             left off. For point, write one plain sentence. Leave prompt empty. For quote, copy the exact words of the \
             passage that anchor it."
        ),
    }
}

fn study_set(spec: &StudySpec, n: usize) -> Option<RouterFormat> {
    let allowed = kinds(&spec.mode)?;
    let limit: i64 = match spec.mode.as_str() {
        "quiz" => i64::from(spec.count),
        "explain" => 3,
        _ => match spec.depth.as_deref() {
            Some("quick") => 2,
            Some("deep") => 10,
            _ => 5,
        },
    };
    let explain = spec.mode == "explain";
    let numbers: Vec<usize> = if explain { vec![n] } else { (1..=n).collect() };
    let item = object_of(&[
        ("passage", passage(numbers.into_iter())),
        ("kind", json!({"type": "string", "enum": allowed})),
        ("point", string()),
        ("prompt", string()),
        ("quote", string()),
    ]);
    let quiz = spec.mode == "quiz";
    Some(RouterFormat {
        name: "study_set",
        budget: 2000.min(220 + limit * 155),
        instruction: format!(
            "{} Every quote must be copied character for character. Use each kind only as listed.",
            study_task(spec, n, limit)
        ),
        ask: None,
        schema: Some(object_of(&[("items", many(&item))])),
        parse: Box::new(move |fields| study_items(fields, n, limit, explain, quiz, allowed)),
    })
}

fn study_items(
    fields: &Map<String, Value>,
    n: usize,
    limit: i64,
    explain: bool,
    quiz: bool,
    allowed: &[&str],
) -> Option<Draft> {
    let limit = usize::try_from(limit).ok()?;
    let mut items = Vec::new();
    for value in fields.get("items")?.as_array()?.iter().take(limit) {
        let line = value.as_object()?;
        let index = int(line.get("passage"))? - 1;
        let fits = usize::try_from(index).is_ok_and(|i| i < n && (!explain || i == n - 1));
        if !fits {
            return None;
        }
        let kind = text(line, "kind", 40).filter(|k| allowed.contains(&k.as_str()))?;
        let point = text(line, "point", TEXT).filter(|p| !p.is_empty())?;
        let prompt = text(line, "prompt", LINE)?;
        if quiz && !prompt.ends_with('?') {
            return None;
        }
        items.push(StudyItem {
            passage: index,
            kind,
            point,
            prompt,
            quote: text(line, "quote", QUOTE)?,
        });
    }
    (!items.is_empty()).then_some(Draft::StudySet(items))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed step fails the test")]

    use super::*;

    fn request(task: &str) -> TaskRequest {
        TaskRequest::new("r1", task, vec!["The lamp was lit.".into(), "She left at dawn.".into()])
    }

    #[test]
    fn explain_parses_only_its_own_fields() {
        let format = RouterFormat::of(&request("explain")).unwrap();
        assert_eq!(format.name, "explanation");
        assert_eq!(
            format.schema.as_ref().unwrap().to_string(),
            r#"{"type":"object","properties":{"meaning":{"type":"string"},"evidence":{"type":"string"}},"required":["meaning","evidence"],"additionalProperties":false}"#
        );
        let draft = format.draft(r#"{"meaning":" Lit. ","evidence":"The lamp"}"#, "");
        assert_eq!(
            draft,
            Some(Draft::Explanation {
                meaning: "Lit.".into(),
                evidence: "The lamp".into()
            })
        );
        assert_eq!(format.draft(r#"{"meaning":"x","evidence":"y","more":1}"#, ""), None);
        assert_eq!(format.draft(r#"{"meaning":"","evidence":"y"}"#, ""), None);
    }

    #[test]
    fn answers_cite_passages_once_each() {
        let mut ask = request("ask");
        ask.question = Some("Who left?".into());
        let format = RouterFormat::of(&ask).unwrap();
        assert_eq!(format.ask.as_deref(), Some("Question: Who left?"));
        let reply = r#"{"title":"She","subtitle":"","facts":[" a ",""],"because":"She left.","citations":[{"passage":2,"label":"dawn"},{"passage":"2","label":"again"}],"followUps":[]}"#;
        let Some(Draft::Answer { facts, citations, .. }) = format.draft(reply, "") else {
            panic!("no answer")
        };
        assert_eq!(facts, ["a"]);
        assert_eq!(
            citations,
            [Citation {
                passage: 1,
                label: "dawn".into()
            }]
        );
        ask.prose = true;
        let prose = RouterFormat::of(&ask).unwrap();
        assert!(prose.prose());
        assert!(matches!(prose.draft("  [1] Yes. ", "why"), Some(Draft::Prose { text, .. }) if text == "[1] Yes."));
    }

    #[test]
    fn a_quiz_set_needs_questions() {
        let mut quiz = request("quiz");
        quiz.study = Some(StudySpec {
            mode: "quiz".into(),
            count: 2,
            lens: None,
            depth: None,
            focus: vec!["Context".into(), "Reasoning".into()],
        });
        let format = RouterFormat::of(&quiz).unwrap();
        assert_eq!(format.budget, 530);
        assert!(format.instruction.ends_with(
            "Revisit these skills where they fit: Context, Reasoning. Every quote must be copied character for character. Use each kind only as listed."
        ));
        let good =
            r#"{"items":[{"passage":1,"kind":"Context","point":"Lit","prompt":"What was lit?","quote":"lamp"}]}"#;
        assert!(matches!(format.draft(good, ""), Some(Draft::StudySet(items)) if items.len() == 1));
        let bad = r#"{"items":[{"passage":1,"kind":"Context","point":"Lit","prompt":"Lit.","quote":"lamp"}]}"#;
        assert_eq!(format.draft(bad, ""), None);
    }
}
