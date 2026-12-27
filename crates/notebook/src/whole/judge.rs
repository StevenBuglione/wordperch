use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Value, json};
use wordperch_contract::types::{NotePageChangeOrigin, NoteScrap, NoteSource};
use wordperch_core::utf16;
use wordperch_notebook_api::{Edits, KeptNote, Place, Tidying, Whole, Wonders};

use super::answer::{self, Answer, Changed, Meets, Moment, Said, Thing, Tie, Wondered};
use super::{BOOK, PAGES, PART};
use crate::tidy::ahead::Ahead;
use crate::tidy::draft::{Steps, Target, Words};
use crate::tidy::quotes::plain;
use crate::tidy::{number, one_idea, question, scrap_source, title};

type Judged<T> = Result<T, &'static str>;

pub(super) const MOST_MADE: usize = 5;
pub(super) const MOST_THINGS: usize = 24;
pub(super) const MOST_TIES: usize = 24;
pub(super) const MOMENTS: usize = 60;
pub(super) const MOST_WONDERED: usize = 16;
pub(super) const MOST_CHANGED: usize = 5;
pub(super) const MOST_MEETS: usize = 5;
const MOST_SOURCES: usize = 20;
const OWN_WORDS: usize = 3;

const UNREADABLE: &str = "whole_unreadable";
const MANY: &str = "whole_too_much";
const SOURCE: &str = "whole_no_such_source";
const CHAPTER: &str = "whole_no_chapter";
const AHEAD: &str = "whole_past_the_reader";
const ELSEWHERE: &str = "whole_other_book_out_of_place";
const BOOKS: &str = "whole_no_one_other_book";
const IDEA: &str = "whole_not_one_idea";
const THING: &str = "whole_no_such_thing";
const SAME: &str = "whole_same_source_twice";
const NO_ID: &str = "whole_no_identifier";

#[derive(Default)]
struct From {
    sources: Vec<NoteSource>,
    pages: Vec<String>,
    chapter: Option<i64>,
    theirs: Vec<String>,
    places: Vec<Place>,
}

struct Judge<'a> {
    whole: &'a Whole,
    ahead: Ahead,
    apart: Ahead,
    steps: Steps,
    page: Target,
    last: Option<String>,
    skip: HashSet<String>,
    written: usize,
}

fn known(whole: &Whole) -> impl Iterator<Item = &str> {
    let read = whole.reading.read.iter().map(|passage| passage.text.as_str());
    let scraps = whole.scraps.iter();
    let scraps = scraps.flat_map(|scrap| [scrap.quote.as_str(), scrap.text.as_str()]);
    let notes = whole.notes.iter();
    let notes = notes.flat_map(|note| [note.title.as_str(), note.block.text.as_str()]);
    [whole.title.as_str()]
        .into_iter()
        .chain(read)
        .chain(scraps)
        .chain(notes)
}

fn few(answer: &Answer) -> bool {
    let things = answer.things.iter().map(|thing| thing.moments.len());
    let ties = answer.ties.iter().map(|tie| tie.moments.len());
    answer.made.len() <= MOST_MADE
        && answer.things.len() <= MOST_THINGS
        && answer.ties.len() <= MOST_TIES
        && things.chain(ties).sum::<usize>() <= MOMENTS
        && answer.wondered.len() <= MOST_WONDERED
        && answer.changed.len() <= MOST_CHANGED
        && answer.meets.len() <= MOST_MEETS
}

pub(super) fn judged(whole: &Whole, answer: &Value) -> Judged<Option<Tidying>> {
    let answer = answer::read(answer).ok_or(UNREADABLE)?;
    if !few(&answer) {
        return Err(MANY);
    }
    let mut judge = Judge::new(whole)?;
    for said in &answer.made {
        judge.made(said)?;
    }
    if placed(whole) {
        let names = judge.things(&answer.things)?;
        judge.ties(&answer.ties, &names)?;
    }
    for asked in &answer.wondered {
        judge.wondered(asked)?;
    }
    for changed in &answer.changed {
        judge.changed(changed)?;
    }
    for meets in &answer.meets {
        judge.meets(meets)?;
    }
    Ok(judge.finish(&answer))
}

pub(super) fn placed(whole: &Whole) -> bool {
    let scraps = whole.scraps.iter().map(|scrap| scrap.chapter);
    let mut chapters = scraps.chain(whole.notes.iter().map(|note| note.chapter));
    chapters.any(|chapter| chapter.is_some())
}

fn target(whole: &Whole, steps: &mut Steps) -> Judged<(Target, Option<String>)> {
    let Some(page) = &whole.page else {
        let target = Target::new(wordperch_store::uuid().map_err(|_| NO_ID)?, whole.title.clone());
        steps.make(&target, BOOK, &whole.book);
        return Ok((target, None));
    };
    steps.open(&page.id, page.revision);
    let ours = page.blocks.iter().filter(|block| !block.by_reader);
    ours.for_each(|block| steps.remove(&page.id, &block.id));
    let kept = page.blocks.iter().rfind(|block| block.by_reader);
    let target = Target::new(page.id.clone(), page.title.clone());
    Ok((target, kept.map(|block| block.id.clone())))
}

impl From {
    fn scrap(&mut self, whole: &Whole, scrap: &NoteScrap) {
        self.sources
            .push(scrap_source(&whole.book, &whole.place.edition, scrap));
        self.theirs.push(plain(&scrap.text));
        self.chapter = self.chapter.max(scrap.chapter);
    }

    fn note(&mut self, note: &KeptNote) {
        self.sources.extend(note.block.sources.iter().cloned());
        if !self.pages.contains(&note.page) {
            self.pages.push(note.page.clone());
        }
        if note.block.by_reader {
            self.theirs.push(plain(&note.block.text));
        }
        self.chapter = self.chapter.max(note.chapter);
    }
}

impl<'a> Judge<'a> {
    fn new(whole: &'a Whole) -> Judged<Self> {
        let mut steps = Steps::new(whole.place.clone());
        let (page, last) = target(whole, &mut steps)?;
        let theirs = whole.page.iter().flat_map(|page| &page.blocks);
        let theirs = theirs.filter(|block| block.by_reader).map(|block| &block.text);
        let others = whole.elsewhere.iter();
        let others: Vec<&str> = others.map(|other| other.note.block.text.as_str()).collect();
        Ok(Self {
            ahead: Ahead::new(&whole.reading.unread, known(whole)),
            apart: Ahead::new(&others.join("\n"), known(whole)),
            skip: theirs.chain(&whole.taken_out).map(|text| plain(text)).collect(),
            whole,
            steps,
            page,
            last,
            written: 0,
        })
    }

    fn from(&self, names: &[String]) -> Judged<From> {
        let mut from = From::default();
        for name in names {
            if let Some(at) = number(name, 's') {
                from.scrap(self.whole, self.whole.scraps.get(at).ok_or(SOURCE)?);
            } else {
                let at = number(name, 'n').ok_or(SOURCE)?;
                from.note(self.whole.notes.get(at).ok_or(SOURCE)?);
            }
        }
        if from.sources.is_empty() && from.pages.is_empty() {
            return Err(SOURCE);
        }
        let mut once: Vec<NoteSource> = Vec::new();
        for source in from.sources {
            if !once.contains(&source) {
                once.push(source);
            }
        }
        once.truncate(MOST_SOURCES);
        from.sources = once;
        Ok(from)
    }

    fn text(&self, text: &str) -> Judged<String> {
        if !one_idea(text) {
            return Err(IDEA);
        }
        self.reached(text)
    }

    fn reached(&self, text: &str) -> Judged<String> {
        if self.apart.told(text) {
            return Err(ELSEWHERE);
        }
        self.not_ahead(text)
    }

    fn not_ahead(&self, text: &str) -> Judged<String> {
        if self.ahead.told(text) {
            return Err(AHEAD);
        }
        Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    fn name(&self, text: &str) -> Judged<String> {
        if title(text) { self.reached(text) } else { Err(IDEA) }
    }

    fn write(
        &mut self,
        part: &str,
        kind: &'static str,
        text: String,
        from: From,
        more: impl IntoIterator<Item = (&'static str, Value)>,
    ) -> Judged<()> {
        let said = plain(&text);
        if self.skip.contains(&said) {
            return Ok(());
        }
        let own = said.split(' ').count() >= OWN_WORDS && from.theirs.iter().any(|theirs| theirs.contains(&said));
        let mut words = Words::new(kind, text);
        words.fields = BTreeMap::from([
            (PART.to_owned(), json!(part)),
            ("kept".to_owned(), json!(self.whole.kept)),
        ]);
        if own {
            words.fields.insert("own".to_owned(), json!(true));
        }
        if !from.pages.is_empty() {
            words.fields.insert(PAGES.to_owned(), json!(from.pages));
        }
        if let Some(chapter) = from.chapter {
            words.fields.insert("chapter".to_owned(), json!(chapter));
        }
        words
            .fields
            .extend(more.into_iter().map(|(name, value)| (name.to_owned(), value)));
        words.sources = from.sources;
        words.places = from.places;
        let block = wordperch_store::uuid().map_err(|_| NO_ID)?;
        let after = self.whole.page.as_ref().and(self.last.as_deref());
        self.steps.add(&self.page.page, &block, words, after);
        self.last = Some(block);
        self.written += 1;
        Ok(())
    }

    fn made(&mut self, said: &Said) -> Judged<()> {
        let (text, from) = (self.text(&said.text)?, self.from(&said.from)?);
        self.write("made", "paragraph", text, from, [])
    }

    fn things(&mut self, things: &[Thing]) -> Judged<HashMap<String, String>> {
        let mut names = HashMap::new();
        for thing in things {
            let name = self.name(&thing.name)?;
            if thing.moments.is_empty() || names.insert(plain(&name), name.clone()).is_some() {
                return Err(THING);
            }
            for moment in &thing.moments {
                let text = self.text(&moment.text)?;
                let kind = json!(thing.kind.name());
                self.moment("thing", text, moment, [("name", json!(name)), ("thing", kind)])?;
            }
        }
        Ok(names)
    }

    fn moment<const N: usize>(
        &mut self,
        part: &str,
        text: String,
        moment: &Moment,
        more: [(&'static str, Value); N],
    ) -> Judged<()> {
        let from = self.from(&moment.from)?;
        if from.chapter.is_none() {
            return Err(CHAPTER);
        }
        let ends = moment.ends.then(|| ("ends", json!(true)));
        self.write(part, "paragraph", text, from, more.into_iter().chain(ends))
    }

    fn ties(&mut self, ties: &[Tie], names: &HashMap<String, String>) -> Judged<()> {
        for tie in ties {
            let known = |name: &str| names.get(&plain(name)).cloned().ok_or(THING);
            let (one, other) = (known(&tie.one)?, known(&tie.other)?);
            if one == other || tie.moments.is_empty() {
                return Err(THING);
            }
            for moment in &tie.moments {
                let text = self.name(&moment.text)?;
                let ends = [("one", json!(one)), ("other", json!(other))];
                self.moment("tie", text, moment, ends)?;
            }
        }
        Ok(())
    }

    fn wondered(&mut self, asked: &Wondered) -> Judged<()> {
        let text = self.text(&asked.question.text)?;
        if !question(&text) {
            return Err(IDEA);
        }
        let from = self.from(&asked.question.from)?;
        let mut more = Vec::new();
        if !utf16::is_blank(&asked.answer.text) {
            let answer = self.text(&asked.answer.text)?;
            let gave = self.from(&asked.answer.from)?;
            let links = json!({"sources": gave.sources, "pages": gave.pages, "chapter": gave.chapter});
            more.extend([("answer", json!(answer)), ("answered", links)]);
        }
        self.write("wondered", "prompt", text, from, more)
    }

    fn changed(&mut self, changed: &Changed) -> Judged<()> {
        let about = self.name(&changed.about)?;
        let (was, now) = (&changed.before, &changed.after);
        let (first, then) = (self.text(&was.text)?, self.text(&now.text)?);
        let (from, by) = (self.from(&was.from)?, self.from(&now.from)?);
        let names = |said: &Said| {
            said.from
                .iter()
                .map(|name| name.trim().to_owned())
                .collect::<HashSet<_>>()
        };
        if names(was) == names(now) {
            return Err(SAME);
        }
        if [&first, &then].into_iter().any(|text| self.skip.contains(&plain(text))) {
            return Ok(());
        }
        let pair = json!(wordperch_store::uuid().map_err(|_| NO_ID)?);
        for (side, text, from) in [("before", first, from), ("after", then, by)] {
            let more = [("about", json!(about)), ("pair", pair.clone()), ("side", json!(side))];
            self.write("changed", "paragraph", text, from, more)?;
        }
        Ok(())
    }

    fn meets(&mut self, meets: &Meets) -> Judged<()> {
        if !one_idea(&meets.text) {
            return Err(IDEA);
        }
        let text = self.not_ahead(&meets.text)?;
        let mut from = self.from(&meets.from)?;
        let mut others = Vec::new();
        for name in &meets.other {
            let at = number(name, 'o').ok_or(SOURCE)?;
            others.push(self.whole.elsewhere.get(at).ok_or(SOURCE)?);
        }
        let first = *others.first().ok_or(BOOKS)?;
        if others.iter().any(|other| other.book != first.book) {
            return Err(BOOKS);
        }
        from.sources.truncate(MOST_SOURCES / 2);
        for other in &others {
            from.note(&other.note);
        }
        from.sources.truncate(MOST_SOURCES);
        from.places.push(first.place.clone());
        let more = [("book", json!(first.book)), ("title", json!(first.title))];
        self.write("meets", "paragraph", text, from, more)
    }

    fn finish(self, answer: &Answer) -> Option<Tidying> {
        if self.written == 0 {
            return None;
        }
        let summary = if self.whole.page.is_some() {
            format!("WordPerch brought your page about {} up to date.", self.whole.title)
        } else {
            format!("WordPerch put {} on one page.", self.whole.title)
        };
        Some(Tidying {
            edits: Edits {
                operation: self.whole.operation.clone(),
                origin: NotePageChangeOrigin::Tidy,
                summary: Some(summary.clone()),
                notice: Some(summary),
                steps: self.steps.finish(None),
            },
            considered: Vec::new(),
            about: answer.about.name().to_owned(),
            asked: false,
            clashes: Vec::new(),
            dropped: Vec::new(),
            wonders: Wonders::default(),
            pairs: Vec::new(),
        })
    }
}
