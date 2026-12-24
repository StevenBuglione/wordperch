use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use wordperch_contract::types::{NotePageChangeOrigin, NoteScrap, NoteSource};
use wordperch_core::utf16;
use wordperch_notebook_api::{Edits, KnownBlock, KnownPage, OpenQuestion, Packet, Passage, StorySoFar, Tidying};

use super::ahead::Ahead;
use super::answer::{self, Answer, Ask, Kind, Note, Reply, Story, number};
use super::draft::{Steps, Target, Words, linked};
use super::quotes::{self, Found};
use super::{ANSWERS, FROM, WORDPERCH, said};
use crate::model::clip;

type Judged<T> = Result<T, &'static str>;

const UNREADABLE: &str = "tidy_unreadable";
const QUOTE: &str = "tidy_quote_not_read";
const AHEAD: &str = "tidy_past_the_reader";
const IDEA: &str = "tidy_not_one_idea";
const PAGE: &str = "tidy_no_such_page";
const SCRAP: &str = "tidy_no_such_scrap";
const TITLE: &str = "tidy_no_title";
const BLOCK: &str = "tidy_block_not_its_own";
const QUESTION: &str = "tidy_no_such_question";
const MANY: &str = "tidy_too_much";
const NOTES_FOR_A_SCRAP: usize = 3;
const MOST_NOTES: usize = 60;
const MOST_LINKS: usize = 8;
const MOST_SOURCES: usize = 20;
const NAMED: usize = 160;

struct Judge<'a> {
    packet: &'a Packet,
    ahead: Ahead,
    steps: Steps,
    targets: Vec<Target>,
    linked: HashSet<(String, String)>,
    rewritten: HashSet<String>,
    first: Option<String>,
    made: usize,
    added_to: HashSet<String>,
}

fn known(packet: &Packet) -> impl Iterator<Item = &str> {
    let read = packet.reading.read.iter().map(|passage| passage.text.as_str());
    let scraps = packet
        .scraps
        .iter()
        .flat_map(|scrap| [scrap.quote.as_str(), scrap.text.as_str()]);
    let pages = packet.pages.iter().flat_map(shown);
    let told = match &packet.story {
        StorySoFar::Ours { page, .. } | StorySoFar::Theirs { page } => Some(page),
        StorySoFar::Untold | StorySoFar::OutOfReach => None,
    };
    let asked = packet.questions.iter().map(|question| question.block.text.as_str());
    let title = [packet.title.as_str()];
    let whole = title.into_iter().chain(read).chain(scraps).chain(pages);
    whole.chain(told.into_iter().flat_map(shown)).chain(asked)
}

fn shown(page: &KnownPage) -> impl Iterator<Item = &str> {
    let title = [page.title.as_str()];
    title
        .into_iter()
        .chain(page.blocks.iter().map(|block| block.text.as_str()))
}

fn marked(scrap: &NoteScrap) -> Option<Passage> {
    Some(Passage {
        chapter: scrap.chapter?,
        href: scrap.href.clone()?,
        start: scrap.start?,
        end: scrap.end?,
        text: scrap.quote.clone(),
    })
}

pub(crate) fn scrap_source(book: &str, edition: &str, scrap: &NoteScrap) -> NoteSource {
    let kind = if scrap.kind == "question" { "message" } else { "note" };
    NoteSource {
        kind: kind.to_owned(),
        id: Some(scrap.id.clone()),
        thread: scrap.thread.clone(),
        book: Some(book.to_owned()),
        edition: scrap.href.as_ref().map(|_| edition.to_owned()),
        href: scrap.href.clone(),
        start: scrap.start,
        end: scrap.end,
        chapter: scrap.chapter,
    }
}

fn new_id() -> Judged<String> {
    wordperch_store::uuid().map_err(|_| "tidy_no_identifier")
}

fn same(a: &str, b: &str) -> bool {
    quotes::plain(a) == quotes::plain(b)
}

pub(super) fn judged(packet: &Packet, answer: &Value) -> Judged<Option<Tidying>> {
    let answer = answer::read(answer).ok_or(UNREADABLE)?;
    let most = MOST_NOTES.min(packet.scraps.len() * NOTES_FOR_A_SCRAP);
    if answer.notes.len() > most || answer.answers.len() > packet.questions.len() {
        return Err(MANY);
    }
    let mut judge = Judge {
        packet,
        ahead: Ahead::new(&packet.reading.unread, known(packet)),
        steps: Steps::new(packet.place.clone()),
        targets: Vec::new(),
        linked: HashSet::new(),
        rewritten: HashSet::new(),
        first: None,
        made: 0,
        added_to: HashSet::new(),
    };
    judge.place(&answer.notes)?;
    let answered = judge.answers(&answer.answers)?;
    for (at, note) in answer.notes.iter().enumerate() {
        judge.note(at, note)?;
    }
    let told = answer.story.as_ref().map_or(Ok(false), |story| judge.story(story))?;
    let asked = answer.ask.as_ref().map_or(Ok(false), |ask| judge.ask(ask))?;
    Ok(judge.finish(&answer, answered.as_deref(), told, asked))
}

impl Judge<'_> {
    fn said(&self, text: &str) -> Judged<String> {
        if self.ahead.told(text) {
            return Err(AHEAD);
        }
        Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    fn idea(&self, text: &str) -> Judged<String> {
        if said::one_idea(text) {
            self.said(text)
        } else {
            Err(IDEA)
        }
    }

    fn quote(&self, quote: &str) -> Judged<Option<Found>> {
        if utf16::is_blank(quote) {
            return Ok(None);
        }
        let kept = self.packet.scraps.iter().filter_map(marked);
        let found = quotes::find(&self.packet.reading.read, quote);
        found
            .or_else(|| quotes::find(&kept.collect::<Vec<_>>(), quote))
            .map(Some)
            .ok_or(QUOTE)
    }

    fn passage(&self, found: &Found) -> NoteSource {
        NoteSource {
            kind: "passage".to_owned(),
            id: None,
            thread: None,
            book: Some(self.packet.book.clone()),
            edition: Some(self.packet.place.edition.clone()),
            href: Some(found.href.clone()),
            start: Some(found.start),
            end: Some(found.end),
            chapter: Some(found.chapter),
        }
    }

    fn source(&self, scrap: &NoteScrap) -> NoteSource {
        scrap_source(&self.packet.book, &self.packet.place.edition, scrap)
    }

    fn page(&self, name: &str) -> Judged<&KnownPage> {
        let at = number(name, 'p').ok_or(PAGE)?;
        self.packet.pages.get(at).ok_or(PAGE)
    }

    fn target(&self, name: &str) -> Judged<Target> {
        if let Some(at) = number(name, 'n') {
            return self.targets.get(at).cloned().ok_or(PAGE);
        }
        let page = self.page(name)?;
        Ok(Target {
            page: page.id.clone(),
            title: page.title.clone(),
        })
    }

    fn place(&mut self, notes: &[Note]) -> Judged<()> {
        for note in notes {
            let target = if utf16::is_blank(&note.page) {
                self.titled(note)?
            } else {
                self.target(&note.page)?
            };
            self.targets.push(target);
        }
        Ok(())
    }

    fn titled(&mut self, note: &Note) -> Judged<Target> {
        if !said::title(&note.title) {
            return Err(TITLE);
        }
        let title = self.said(&note.title)?;
        let held = self.packet.pages.iter().find(|page| same(&page.title, &title));
        if let Some(held) = held {
            return Ok(Target {
                page: held.id.clone(),
                title: held.title.clone(),
            });
        }
        if let Some(made) = self.targets.iter().find(|made| same(&made.title, &title)) {
            return Ok(made.clone());
        }
        let target = Target { page: new_id()?, title };
        self.steps.make(&target, note.kind.name(), &self.packet.book);
        self.made += 1;
        Ok(target)
    }

    fn held(&self, page: &str) -> Option<&KnownPage> {
        self.packet.pages.iter().find(|held| held.id == page)
    }

    fn open(&mut self, page: &str) {
        if let Some(revision) = self.held(page).map(|held| held.revision) {
            self.steps.open(page, revision);
            self.added_to.insert(page.to_owned());
        }
        if self.first.is_none() {
            self.first = Some(page.to_owned());
        }
    }

    fn sources(&self, note: &Note) -> Judged<Vec<NoteSource>> {
        let mut seen = HashSet::new();
        let mut sources = Vec::new();
        for name in &note.scraps {
            let scrap = number(name, 's')
                .and_then(|at| self.packet.scraps.get(at))
                .ok_or(SCRAP)?;
            if seen.insert(scrap.id.as_str()) {
                sources.push(self.source(scrap));
            }
        }
        if sources.is_empty() { Err(SCRAP) } else { Ok(sources) }
    }

    fn note(&mut self, at: usize, note: &Note) -> Judged<()> {
        let target = self.targets.get(at).cloned().ok_or(PAGE)?;
        let text = self.idea(&note.text)?;
        if note.kind == Kind::Question && !said::question(&text) {
            return Err(IDEA);
        }
        if note.links.len() > MOST_LINKS {
            return Err(MANY);
        }
        let mut sources = self.sources(note)?;
        if sources.len() >= MOST_SOURCES {
            return Err(MANY);
        }
        let quote = self.quote(&note.quote)?;
        let mut links = Vec::new();
        for name in &note.links {
            links.push(self.target(name)?);
        }
        self.open(&target.page);
        let old = self.replaced(note, &target.page)?;
        if let Some(old) = &old {
            let again = old.links.iter().filter_map(|page| self.held(page));
            links.extend(again.map(|page| Target {
                page: page.id.clone(),
                title: page.title.clone(),
            }));
            let kept = old.sources.iter().filter(|source| !sources.contains(source));
            let kept: Vec<NoteSource> = kept.cloned().collect();
            sources.extend(kept);
        }
        let whole =
            |old: &KnownBlock| sources.len() <= MOST_SOURCES && old.links.iter().all(|page| self.held(page).is_some());
        let rewrites = old.filter(whole);
        sources.truncate(MOST_SOURCES);
        let kind = if note.kind == Kind::Question {
            "prompt"
        } else {
            "paragraph"
        };
        let mut words = Words::new(kind, text);
        words.sources = sources;
        self.write(&target, words, &links, rewrites, quote)
    }

    fn replaced(&mut self, note: &Note, page: &str) -> Judged<Option<KnownBlock>> {
        if utf16::is_blank(&note.replaces) {
            return Ok(None);
        }
        let at = number(&note.replaces, 'b').ok_or(BLOCK)?;
        let mut blocks = self
            .packet
            .pages
            .iter()
            .flat_map(|held| held.blocks.iter().map(move |block| (held, block)));
        let (held, block) = blocks.nth(at).ok_or(BLOCK)?;
        let ours = held.id == page && !block.by_reader && block.kind == "paragraph" && note.kind != Kind::Question;
        if ours && self.rewritten.insert(block.id.clone()) {
            Ok(Some(block.clone()))
        } else {
            Err(BLOCK)
        }
    }

    fn write(
        &mut self,
        target: &Target,
        mut words: Words,
        links: &[Target],
        rewrites: Option<KnownBlock>,
        quote: Option<Found>,
    ) -> Judged<()> {
        let mut wanted: Vec<&Target> = Vec::new();
        for link in links.iter().filter(|link| link.page != target.page) {
            if !wanted.contains(&link) {
                wanted.push(link);
            }
        }
        let (spans, left) = linked(&words.text, &wanted);
        words.spans = spans;
        let mut last = if let Some(old) = rewrites {
            words.fields = old.fields;
            self.steps.change(&target.page, &old.id, words);
            old.id
        } else {
            let block = new_id()?;
            self.steps.add(&target.page, &block, words, None);
            block
        };
        if let Some(found) = quote {
            let block = new_id()?;
            let mut passage = Words::new("passage", found.text.clone());
            passage.sources = vec![self.passage(&found)];
            self.steps.add(&target.page, &block, passage, Some(&last));
            last = block;
        }
        for link in left {
            let already = self
                .held(&target.page)
                .is_some_and(|held| held.links.contains(&link.page));
            if !already && self.linked.insert((target.page.clone(), link.page.clone())) {
                let block = new_id()?;
                self.steps.add(&target.page, &block, Words::link(link), Some(&last));
                last = block;
            }
        }
        Ok(())
    }

    fn people(&self) -> Vec<Target> {
        let held = self.packet.pages.iter().filter(|page| page.kind == "person");
        held.map(|page| Target {
            page: page.id.clone(),
            title: page.title.clone(),
        })
        .collect()
    }

    fn story(&mut self, story: &Story) -> Judged<bool> {
        if utf16::is_blank(&story.text) {
            return Ok(false);
        }
        if !said::story(&story.text) {
            return Err(IDEA);
        }
        let text = self.said(&story.text)?;
        let people = self.people();
        let mut words = Words::new("paragraph", text);
        words.spans = linked(&words.text, &people.iter().collect::<Vec<_>>()).0;
        match &self.packet.story {
            StorySoFar::OutOfReach => return Err(UNREADABLE),
            StorySoFar::Untold => {
                let title = if said::title(&story.title) {
                    self.said(&story.title)?
                } else {
                    "The story so far".to_owned()
                };
                let target = Target { page: new_id()?, title };
                self.steps.make(&target, "story", &self.packet.book);
                self.steps.add(&target.page, &new_id()?, words, None);
            }
            StorySoFar::Ours { page, block } => {
                words.fields.clone_from(&block.fields);
                words.sources.clone_from(&block.sources);
                self.steps.open(&page.id, page.revision);
                self.steps.change(&page.id, &block.id, words);
            }
            StorySoFar::Theirs { page } => {
                self.steps.open(&page.id, page.revision);
                self.steps.add(&page.id, &new_id()?, words, None);
            }
        }
        Ok(true)
    }

    fn answers(&mut self, replies: &[Reply]) -> Judged<Option<String>> {
        let mut first: HashMap<usize, String> = HashMap::new();
        for reply in replies {
            let at = number(&reply.question, 'q').ok_or(QUESTION)?;
            let question = self.packet.questions.get(at).ok_or(QUESTION)?;
            let text = self.idea(&reply.answer)?;
            let found = self.quote(&reply.quote)?.ok_or(QUOTE)?;
            if first.insert(at, question.block.text.clone()).is_some() {
                return Err(QUESTION);
            }
            self.answered(question, text, &found)?;
        }
        Ok(first
            .into_iter()
            .min_by_key(|(at, _)| *at)
            .map(|(_, question)| question))
    }

    fn answered(&mut self, question: &OpenQuestion, text: String, found: &Found) -> Judged<()> {
        self.steps.open(&question.page, question.revision);
        if self.first.is_none() {
            self.first = Some(question.page.clone());
        }
        let (block, source) = (&question.block, self.passage(found));
        if block.by_reader {
            let mut words = Words::new("paragraph", text);
            words.fields.insert(ANSWERS.to_owned(), json!(block.id));
            words.sources = vec![source];
            self.steps.add(&question.page, &new_id()?, words, Some(&block.id));
            return Ok(());
        }
        let mut words = Words::new("prompt", block.text.clone());
        words.fields.clone_from(&block.fields);
        words.fields.insert("answer".to_owned(), json!(text));
        words.sources.clone_from(&block.sources);
        words.sources.truncate(MOST_SOURCES - 1);
        words.sources.push(source);
        self.steps.change(&question.page, &block.id, words);
        Ok(())
    }

    fn ask(&mut self, ask: &Ask) -> Judged<bool> {
        if utf16::is_blank(&ask.text) {
            return Ok(false);
        }
        if !self.packet.may_ask {
            return Err(UNREADABLE);
        }
        if !said::short_question(&ask.text) {
            return Err(IDEA);
        }
        let text = self.said(&ask.text)?;
        let target = self.target(&ask.page)?;
        self.open(&target.page);
        let mut words = Words::new("prompt", text);
        words.fields.insert(FROM.to_owned(), json!(WORDPERCH));
        self.steps.add(&target.page, &new_id()?, words, None);
        Ok(true)
    }

    fn finish(self, answer: &Answer, answered: Option<&str>, told: bool, asked: bool) -> Option<Tidying> {
        let steps = self.steps.finish(self.first.as_deref());
        if steps.is_empty() {
            return None;
        }
        let summary = summary(self.made, self.added_to.len(), answer.answers.len(), told);
        let notice = answered.map_or_else(
            || summary.clone(),
            |question| {
                format!(
                    "What you read answers your question: \u{201c}{}\u{201d}",
                    clip(question, NAMED)
                )
            },
        );
        Some(Tidying {
            edits: Edits {
                operation: self.packet.operation.clone(),
                origin: NotePageChangeOrigin::Tidy,
                summary: Some(summary),
                notice: Some(notice),
                steps,
            },
            considered: self.packet.scraps.iter().map(|scrap| scrap.id.clone()).collect(),
            about: answer.about.name().to_owned(),
            asked,
        })
    }
}

fn counted(count: usize, one: &str, more: &str) -> Option<String> {
    match count {
        0 => None,
        1 => Some(one.to_owned()),
        _ => Some(more.replace('#', &count.to_string())),
    }
}

fn summary(made: usize, added_to: usize, answered: usize, told: bool) -> String {
    let parts = [
        counted(made, "made a page", "made # pages"),
        counted(added_to, "added to a page", "added to # pages"),
        counted(answered, "answered a question", "answered # questions"),
        told.then(|| "brought the story up to date".to_owned()),
    ];
    let mut parts: Vec<String> = parts.into_iter().flatten().collect();
    let last = parts.pop().unwrap_or_else(|| "tidied your notes".to_owned());
    if parts.is_empty() {
        format!("WordPerch {last}.")
    } else {
        format!("WordPerch {} and {last}.", parts.join(", "))
    }
}
