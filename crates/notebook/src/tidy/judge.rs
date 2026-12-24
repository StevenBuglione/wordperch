use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use wordperch_contract::types::{NotePageChangeOrigin, NoteScrap, NoteSource};
use wordperch_core::utf16;
use wordperch_notebook_api::{Edits, KnownBlock, KnownPage, OpenQuestion, Packet, Passage, StorySoFar, Tidying};

use super::ahead::Ahead;
use super::answer::{self, About, Answer, Ask, Kind, Note, Reply, Story, number};
use super::draft::{Steps, Target, Words, linked};
use super::facts::Facts;
use super::quotes::{self, Found};
use super::{ANSWERS, FROM, WORDPERCH, replaceable, said};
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
const FACT: &str = "tidy_fact_not_in_the_book";
const MOST_NOTES: usize = 60;
const MOST_LINKS: usize = 8;
const MOST_SOURCES: usize = 20;
const NAMED: usize = 160;

struct Fit {
    at: usize,
    text: String,
    sources: Vec<NoteSource>,
    quote: Option<Found>,
    old: Option<KnownBlock>,
}

struct Judge<'a> {
    packet: &'a Packet,
    ahead: Ahead,
    facts: Facts,
    persons: HashSet<String>,
    everyone: Vec<Target>,
    said: String,
    steps: Steps,
    targets: Vec<Option<Target>>,
    linked: HashSet<(String, String)>,
    rewritten: HashSet<String>,
    dropped: Vec<&'static str>,
    first: Option<String>,
    made: usize,
    settled: usize,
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

fn told_by_book_or_reader(packet: &Packet) -> impl Iterator<Item = &str> {
    let read = packet.reading.read.iter().map(|passage| passage.text.as_str());
    let scraps = packet
        .scraps
        .iter()
        .flat_map(|scrap| [scrap.quote.as_str(), scrap.text.as_str()]);
    let blocks = packet.pages.iter().flat_map(|page| &page.blocks);
    let own = blocks.filter(|block| block.by_reader).map(|block| block.text.as_str());
    [packet.title.as_str()].into_iter().chain(read).chain(scraps).chain(own)
}

fn chapters(packet: &Packet) -> u64 {
    let last = packet.reading.read.iter().map(|passage| passage.chapter).max();
    last.and_then(|last| u64::try_from(last).ok()).unwrap_or(0)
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

fn kept(page: &KnownPage) -> Target {
    Target::new(page.id.clone(), page.title.clone())
}

fn new_id() -> Judged<String> {
    wordperch_store::uuid().map_err(|_| "tidy_no_identifier")
}

fn same(a: &str, b: &str) -> bool {
    quotes::plain(a) == quotes::plain(b)
}

pub(super) fn judged(packet: &Packet, answer: &Value) -> Judged<Option<Tidying>> {
    let answer = answer::read(answer).ok_or(UNREADABLE)?;
    if answer.notes.len() > MOST_NOTES {
        return Err(MANY);
    }
    let mut judge = Judge {
        packet,
        ahead: Ahead::new(&packet.reading.unread, known(packet)),
        facts: Facts::new(told_by_book_or_reader(packet), chapters(packet)),
        persons: packet
            .pages
            .iter()
            .filter(|page| page.kind == "person")
            .map(|page| page.id.clone())
            .collect(),
        everyone: Vec::new(),
        said: quotes::plain(&known(packet).collect::<Vec<_>>().join("\n")),
        steps: Steps::new(packet.place.clone()),
        targets: vec![None; answer.notes.len()],
        linked: HashSet::new(),
        rewritten: HashSet::new(),
        dropped: Vec::new(),
        first: None,
        made: 0,
        settled: 0,
        added_to: HashSet::new(),
    };
    judge.never_misleads(&answer)?;
    let answered = judge.answers(&answer.answers)?;
    judge.notes(&answer.notes)?;
    let told = match &answer.story {
        Some(story) => judge.story(story, answer.about)?,
        None => false,
    };
    let asked = match &answer.ask {
        Some(ask) => judge.ask(ask)?,
        None => false,
    };
    judge.finish(&answer, answered.as_deref(), told, asked)
}

impl Judge<'_> {
    fn never_misleads(&self, answer: &Answer) -> Judged<()> {
        let notes = answer.notes.iter().flat_map(|note| [&note.title, &note.text]);
        let story = answer.story.iter().flat_map(|story| [&story.title, &story.text]);
        let replies = answer.answers.iter().map(|reply| &reply.answer);
        let asked = answer.ask.iter().map(|ask| &ask.text);
        for text in notes.chain(story).chain(replies).chain(asked) {
            if self.ahead.told(text) {
                return Err(AHEAD);
            }
            let misquoted = said::quoted(text).any(|quote| !self.said.contains(&quotes::plain(quote)));
            if misquoted {
                return Err(QUOTE);
            }
        }
        let quotes = answer.notes.iter().map(|note| &note.quote);
        for quote in quotes.chain(answer.answers.iter().map(|reply| &reply.quote)) {
            self.quote(quote)?;
        }
        Ok(())
    }

    fn drop(&mut self, code: &'static str) {
        self.dropped.push(code);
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
        let kind = if scrap.kind == "question" { "message" } else { "note" };
        NoteSource {
            kind: kind.to_owned(),
            id: Some(scrap.id.clone()),
            thread: scrap.thread.clone(),
            book: Some(self.packet.book.clone()),
            edition: scrap.href.as_ref().map(|_| self.packet.place.edition.clone()),
            href: scrap.href.clone(),
            start: scrap.start,
            end: scrap.end,
            chapter: scrap.chapter,
        }
    }

    fn page(&self, name: &str) -> Judged<&KnownPage> {
        let at = number(name, 'p').ok_or(PAGE)?;
        self.packet.pages.get(at).ok_or(PAGE)
    }

    fn target(&self, name: &str) -> Judged<Target> {
        if let Some(at) = number(name, 'n') {
            return self.targets.get(at).cloned().flatten().ok_or(PAGE);
        }
        self.page(name).map(kept)
    }

    fn place(&mut self, at: usize, notes: &[Note]) -> Judged<Target> {
        if let Some(target) = self.targets.get(at).cloned().flatten() {
            return Ok(target);
        }
        let note = notes.get(at).ok_or(PAGE)?;
        let target = if utf16::is_blank(&note.page) {
            self.titled(note)?
        } else if let Some(earlier) = number(&note.page, 'n') {
            if earlier >= at {
                return Err(PAGE);
            }
            self.place(earlier, notes)?
        } else {
            self.page(&note.page).map(kept)?
        };
        if let Some(held) = self.targets.get_mut(at) {
            *held = Some(target.clone());
        }
        Ok(target)
    }

    fn titled(&mut self, note: &Note) -> Judged<Target> {
        if !said::title(&note.title) {
            return Err(TITLE);
        }
        let title = said::line(&note.title);
        if let Some(held) = self.packet.pages.iter().find(|page| same(&page.title, &title)) {
            return Ok(kept(held));
        }
        let mut made = self.targets.iter().flatten();
        if let Some(made) = made.find(|made| same(&made.title, &title)) {
            return Ok(made.clone());
        }
        let target = Target::new(new_id()?, title);
        self.steps.make(&target, note.kind.name(), &self.packet.book);
        if note.kind == Kind::Person {
            self.persons.insert(target.page.clone());
        }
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

    fn fit(&mut self, at: usize, note: &Note) -> Judged<Fit> {
        if !said::one_idea(&note.text) {
            return Err(IDEA);
        }
        let text = said::line(&note.text);
        let asks = note.kind == Kind::Question;
        if asks && !said::question(&text) {
            return Err(IDEA);
        }
        let true_to_the_book = if asks {
            self.facts.a_question_is_true(&text)
        } else {
            self.facts.numbers_are_known(&text)
        };
        if !true_to_the_book {
            return Err(FACT);
        }
        let mut sources = self.sources(note)?;
        sources.truncate(MOST_SOURCES - 1);
        let quote = self.quote(&note.quote)?;
        let old = self.replaced(note)?;
        Ok(Fit {
            at,
            text,
            sources,
            quote,
            old,
        })
    }

    fn notes(&mut self, notes: &[Note]) -> Judged<()> {
        let most = said::most_notes(self.packet.scraps.len());
        let mut placed: Vec<(Fit, Target)> = Vec::new();
        for (at, note) in notes.iter().enumerate() {
            if placed.len() == most {
                self.drop(MANY);
                continue;
            }
            let fit = self.fit(at, note);
            match fit.and_then(|fit| Ok((fit, self.place(at, notes)?))) {
                Ok(fit) => placed.push(fit),
                Err(code) => self.drop(code),
            }
        }
        self.everyone = self.introduced();
        for (fit, target) in placed {
            if let Some(note) = notes.get(fit.at) {
                self.note(note, fit, &target)?;
            }
        }
        Ok(())
    }

    fn introduced(&self) -> Vec<Target> {
        let mut all: Vec<Target> = self.packet.pages.iter().map(kept).collect();
        for made in self.targets.iter().flatten() {
            if all.iter().all(|target| target.page != made.page) {
                all.push(made.clone());
            }
        }
        let called = |target: &Target| {
            let title = self.persons.contains(&target.page).then_some(&target.title);
            title.map_or_else(Vec::new, |title| self.facts.names_in(title))
        };
        let names: Vec<Vec<String>> = all.iter().map(called).collect();
        for (at, target) in all.iter_mut().enumerate() {
            let own = names.get(at).into_iter().flatten();
            let only_theirs = |name: &&String| names.iter().filter(|others| others.contains(name)).count() == 1;
            target.called = own.filter(only_theirs).cloned().collect();
        }
        all
    }

    fn links(&mut self, note: &Note, text: &str) -> Vec<Target> {
        let mut asked = Vec::new();
        for name in note.links.iter().take(MOST_LINKS) {
            match self.target(name) {
                Ok(target) => asked.push(target.page),
                Err(code) => self.drop(code),
            }
        }
        let every: Vec<&Target> = self.everyone.iter().collect();
        let (_, unsaid) = linked(text, &every);
        let wanted = |target: &&Target| asked.contains(&target.page) || !unsaid.contains(target);
        self.everyone.iter().filter(wanted).cloned().collect()
    }

    fn note(&mut self, note: &Note, fit: Fit, target: &Target) -> Judged<()> {
        let mut links = self.links(note, &fit.text);
        let (mut sources, old) = (fit.sources, fit.old);
        self.open(&target.page);
        if let Some(old) = &old {
            links.extend(old.links.iter().filter_map(|page| self.held(page)).map(kept));
            let more = old.sources.iter().filter(|source| !sources.contains(source));
            let more: Vec<NoteSource> = more.cloned().collect();
            sources.extend(more);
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
        let mut words = Words::new(kind, fit.text);
        words.sources = sources;
        self.write(target, words, &links, rewrites, fit.quote)
    }

    fn replaced(&mut self, note: &Note) -> Judged<Option<KnownBlock>> {
        if utf16::is_blank(&note.replaces) {
            return Ok(None);
        }
        let page = self.page(&note.page).map_err(|_| BLOCK)?.id.clone();
        let at = number(&note.replaces, 'b').ok_or(BLOCK)?;
        let (held, block) = replaceable(self.packet).nth(at).ok_or(BLOCK)?;
        if held.id == page && note.kind != Kind::Question && self.rewritten.insert(block.id.clone()) {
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

    fn story(&mut self, story: &Story, about: About) -> Judged<bool> {
        if utf16::is_blank(&story.text) {
            return Ok(false);
        }
        if !said::story(&story.text) {
            self.drop(IDEA);
            return Ok(false);
        }
        if !self.facts.numbers_are_known(&story.text) {
            self.drop(FACT);
            return Ok(false);
        }
        let people = self
            .everyone
            .iter()
            .filter(|target| self.persons.contains(&target.page));
        let mut words = Words::new("paragraph", said::paragraphs(&story.text));
        words.spans = linked(&words.text, &people.collect::<Vec<_>>()).0;
        match &self.packet.story {
            StorySoFar::OutOfReach => return Err(UNREADABLE),
            StorySoFar::Untold => {
                let target = Target::new(new_id()?, story_title(&story.title, about));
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
            let packet = self.packet;
            let asked = number(&reply.question, 'q').and_then(|at| Some((at, packet.questions.get(at)?)));
            let Some((at, question)) = asked.filter(|(at, _)| !first.contains_key(at)) else {
                self.drop(QUESTION);
                continue;
            };
            if !said::one_idea(&reply.answer) {
                self.drop(IDEA);
                continue;
            }
            let Some(found) = self.quote(&reply.quote)? else {
                self.drop(QUOTE);
                continue;
            };
            if !self.facts.numbers_are_known(&reply.answer) {
                self.drop(FACT);
                continue;
            }
            first.insert(at, question.block.text.clone());
            self.settled += 1;
            self.answered(question, said::line(&reply.answer), &found)?;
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
        let text = said::line(&ask.text);
        let fault = if !said::short_question(&text) {
            Some(IDEA)
        } else if !self.facts.a_question_is_true(&text) {
            Some(FACT)
        } else {
            None
        };
        let target = match (fault, self.target(&ask.page)) {
            (Some(code), _) | (None, Err(code)) => {
                self.drop(code);
                return Ok(false);
            }
            (None, Ok(target)) => target,
        };
        self.open(&target.page);
        let mut words = Words::new("prompt", text);
        words.fields.insert(FROM.to_owned(), json!(WORDPERCH));
        self.steps.add(&target.page, &new_id()?, words, None);
        Ok(true)
    }

    fn finish(self, answer: &Answer, answered: Option<&str>, told: bool, asked: bool) -> Judged<Option<Tidying>> {
        let steps = self.steps.finish(self.first.as_deref());
        if steps.is_empty() {
            return self.dropped.first().map_or(Ok(None), |code| Err(*code));
        }
        let summary = summary(self.made, self.added_to.len(), self.settled, told);
        let notice = answered.map_or_else(
            || summary.clone(),
            |question| {
                format!(
                    "What you read answers your question: \u{201c}{}\u{201d}",
                    clip(question, NAMED)
                )
            },
        );
        Ok(Some(Tidying {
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
            dropped: self.dropped,
        }))
    }
}

fn story_title(title: &str, about: About) -> String {
    let ours = match about {
        About::Fiction => "The story so far",
        About::Nonfiction => "The argument so far",
    };
    let english = ["The story so far", "The argument so far"]
        .iter()
        .any(|known| same(known, title));
    if english || !said::title(title) {
        ours.to_owned()
    } else {
        said::line(title)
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
