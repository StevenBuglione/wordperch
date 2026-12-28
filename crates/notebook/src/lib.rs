use workspace_hack as _;

mod apply;
mod archive;
mod check;
mod diary;
mod fence;
mod forget;
mod journal;
mod markdown;
mod model;
mod order;
mod pairs;
mod plan;
mod printed;
mod quiet;
mod read;
mod recall;
mod record;
mod telling;
mod tidy;
mod undo;
mod way;
mod whole;
mod writing;

use serde_json::Value;
use wordperch_contract::types::{
    BookJournal, NotePage, NotePageChanged, NotePageHistory, NotePageUndone, NotePages, NotePair, NoteScrap,
    NotebookHome, NotebookWay,
};
use wordperch_core::language::Language;
use wordperch_notebook_api::{
    Applied, Asking, Diary, DiaryWish, Edits, Eyes, Goal, Keeper, Markdown, Offered, Outcome, Packet, Ports, Recall,
    Recalled, Restored, Reworked, RuleWish, Search, Tidied, Tidying, Trying, Whole, Writing,
};
use wordperch_store::{Connection, Result, Sqlite};

#[derive(Debug, Clone, Copy, Default)]
pub struct Notebook;

impl wordperch_notebook_api::Notebook<Sqlite> for Notebook {
    #[inline]
    fn home<P: Ports<Sqlite>>(db: &Connection, reader: &str, now: i64, language: Language) -> Result<NotebookHome> {
        journal::home::<P>(db, reader, now, language)
    }

    #[inline]
    fn pages<P: Ports<Sqlite>>(db: &Connection, reader: &str, search: &Search) -> Result<NotePages> {
        read::pages::<P>(db, reader, search)
    }

    #[inline]
    fn page(db: &Connection, reader: &str, page: &str) -> Result<NotePage> {
        read::page(db, reader, page)
    }

    #[inline]
    fn history(db: &Connection, reader: &str, page: &str, before: Option<i64>) -> Result<NotePageHistory> {
        record::history(db, reader, page, before)
    }

    #[inline]
    fn journal<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        before: Option<&str>,
    ) -> Result<BookJournal> {
        journal::journal::<P>(db, reader, book, before)
    }

    #[inline]
    fn markdown<P: Ports<Sqlite>>(db: &Connection, reader: &str, page: &str, language: Language) -> Result<Markdown> {
        markdown::one::<P>(db, reader, page, language)
    }

    #[inline]
    fn apply<P: Ports<Sqlite>>(db: &Connection, reader: &str, edits: &Edits, now: i64) -> Result<Outcome> {
        apply::apply::<P>(db, reader, edits, now)
    }

    #[inline]
    fn answer(db: &Connection, reader: &str, applied: &Applied) -> Result<NotePageChanged> {
        apply::answer(db, reader, applied)
    }

    #[inline]
    fn undo(db: &Connection, reader: &str, change: &str, now: i64) -> Result<NotePageUndone> {
        undo::undo(db, reader, change, now)
    }

    #[inline]
    fn readable<P: Ports<Sqlite>>(db: &Connection, reader: &str, page: &str) -> Result<NotePage> {
        fence::readable::<P>(db, reader, page)
    }

    #[inline]
    fn recalled<P: Ports<Sqlite>>(db: &Connection, reader: &str, recall: &Recall) -> Result<Vec<Recalled>> {
        recall::recalled::<P>(db, reader, recall)
    }

    #[inline]
    fn pairs<P: Ports<Sqlite>>(db: &Connection, reader: &str, page: &str) -> Result<Vec<NotePair>> {
        pairs::pairs::<P>(db, reader, page)
    }

    #[inline]
    fn remove_pair(db: &Connection, reader: &str, pair: &str, now: i64) -> Result<Vec<String>> {
        pairs::remove(db, reader, pair, now)
    }

    #[inline]
    fn scraps<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Vec<NoteScrap>> {
        journal::scraps::<P>(db, reader, book)
    }

    #[inline]
    fn diary(db: &Connection, reader: &str, page: &str) -> Result<Diary> {
        diary::diary(db, reader, page)
    }

    #[inline]
    fn has_room_for_a_page(db: &Connection, reader: &str) -> Result<bool> {
        diary::has_room(db, reader)
    }

    #[inline]
    fn write_in_diary<P: Ports<Sqlite>>(db: &Connection, reader: &str, wish: &DiaryWish<'_>, now: i64) -> Result<()> {
        diary::write::<P>(db, reader, wish, now)
    }

    #[inline]
    fn take_from_diary(db: &Connection, reader: &str, entry: &str, now: i64) -> Result<bool> {
        diary::take_back(db, reader, entry, now)
    }

    #[inline]
    fn forget_diary<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        now: i64,
    ) -> Result<Vec<(String, i64)>> {
        forget::forget_diary::<P>(db, reader, book, now)
    }

    #[inline]
    fn drafted<P: Ports<Sqlite>>(db: &Connection, reader: &str, writing: &Writing) -> Result<Edits> {
        writing::drafted::<P>(db, reader, writing)
    }

    #[inline]
    fn last_written(db: &Connection, reader: &str, page: Option<&str>, since: i64) -> Result<Option<String>> {
        record::last_written(db, reader, page, since)
    }

    #[inline]
    fn new_scraps<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, now: i64) -> Result<Vec<NoteScrap>> {
        tidy::new_scraps::<P>(db, reader, book, now)
    }

    #[inline]
    fn packet<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, now: i64) -> Result<Option<Packet>> {
        tidy::packet::<P>(db, reader, book, now)
    }

    #[inline]
    fn asking(packet: &Packet) -> Asking {
        tidy::asking(packet)
    }

    #[inline]
    fn judged(packet: &Packet, answer: &Value) -> std::result::Result<Option<Tidying>, &'static str> {
        tidy::judged(packet, answer)
    }

    #[inline]
    fn tidy<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        packet: &Packet,
        tidying: &Tidying,
        now: i64,
    ) -> Result<Tidied> {
        tidy::tidy::<P>(db, reader, packet, tidying, now)
    }

    #[inline]
    fn chapter_question<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Option<Offered>> {
        quiet::offered::<P>(db, reader, book)
    }

    #[inline]
    fn answer_chapter_question<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        question: &str,
        choice: Option<u8>,
        now: i64,
    ) -> Result<()> {
        quiet::answered::<P>(db, reader, (book, question), choice, now)
    }

    #[inline]
    fn chapter_question_shown<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        question: &str,
        operation: &str,
        now: i64,
    ) -> Result<()> {
        quiet::shown::<P>(db, reader, (book, question), operation, now)
    }

    #[inline]
    fn chapter_questions_passed_over(db: &Connection, reader: &str) -> Result<bool> {
        quiet::passed_over(db, reader)
    }

    #[inline]
    fn start_counting_chapter_questions_again(db: &Connection, reader: &str) -> Result<()> {
        quiet::count_again(db, reader)
    }

    #[inline]
    fn whole<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, finished: i64) -> Result<Option<Whole>> {
        whole::whole::<P>(db, reader, book, finished)
    }

    #[inline]
    fn asking_whole(whole: &Whole) -> Asking {
        whole::asking(whole)
    }

    #[inline]
    fn judged_whole(whole: &Whole, answer: &Value) -> std::result::Result<Option<Tidying>, &'static str> {
        whole::judged(whole, answer)
    }

    #[inline]
    fn save_whole<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        whole: &Whole,
        written: &Tidying,
        now: i64,
    ) -> Result<Tidied> {
        whole::save::<P>(db, reader, whole, written, now)
    }

    #[inline]
    fn way<P: Ports<Sqlite>>(db: &Connection, reader: &str, eyes: Eyes) -> Result<NotebookWay> {
        way::way::<P>(db, reader, eyes)
    }

    #[inline]
    fn choose_layout(db: &Connection, reader: &str, layout: &str, now: i64) -> Result<()> {
        way::choose(db, reader, layout, now)
    }

    #[inline]
    fn add_rule<P: Ports<Sqlite>>(db: &Connection, reader: &str, rule: &RuleWish, now: i64) -> Result<String> {
        way::add::<P>(db, reader, rule, now)
    }

    #[inline]
    fn change_rule<P: Ports<Sqlite>>(db: &Connection, reader: &str, id: &str, rule: &RuleWish, now: i64) -> Result<()> {
        way::change::<P>(db, reader, id, rule, now)
    }

    #[inline]
    fn remove_rule(db: &Connection, reader: &str, id: &str) -> Result<()> {
        way::remove(db, reader, id)
    }

    #[inline]
    fn trying<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        page: &str,
        goal: &Goal,
        operation: &str,
    ) -> Result<Trying> {
        way::trying::<P>(db, reader, page, goal, operation)
    }

    #[inline]
    fn begin_trial(db: &Connection, reader: &str, trying: &Trying, now: i64) -> Result<()> {
        way::begin(db, reader, trying, now)
    }

    fn begun_trial(db: &Connection, reader: &str, operation: &str) -> Result<Option<(String, Goal)>> {
        way::begun(db, reader, operation)
    }

    fn trial_lines(trying: &Trying) -> Vec<String> {
        way::lines(trying)
    }

    fn asking_trial(trying: &Trying) -> Asking {
        way::asking(trying)
    }

    #[inline]
    fn judged_trial(trying: &Trying, answer: &Value) -> std::result::Result<Vec<Reworked>, &'static str> {
        way::judged(trying, answer)
    }

    #[inline]
    fn save_trial<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        trying: &Trying,
        lines: &[Reworked],
        turn: Option<&str>,
        now: i64,
    ) -> Result<Tidied> {
        way::save::<P>(db, reader, trying, lines, turn, now)
    }

    #[inline]
    fn keep_trial<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        by: Keeper<'_>,
        now: i64,
    ) -> Result<Option<Applied>> {
        way::keep::<P>(db, reader, by, now)
    }

    #[inline]
    fn leave_trial(db: &Connection, reader: &str) -> Result<()> {
        way::leave(db, reader)
    }

    #[inline]
    fn forget_tidied<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: &str,
        now: i64,
    ) -> Result<Vec<(String, i64)>> {
        forget::forget_tidied::<P>(db, reader, book, now)
    }

    #[inline]
    fn export<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: Option<&str>) -> Result<Value> {
        archive::export::<P>(db, reader, book)
    }

    #[inline]
    fn restore(db: &Connection, reader: &str, exported: &Value) -> Result<Restored> {
        archive::restore(db, reader, exported)
    }

    #[inline]
    fn exported_markdown<P: Ports<Sqlite>>(
        db: &Connection,
        reader: &str,
        book: Option<&str>,
        language: Language,
    ) -> Result<Vec<Markdown>> {
        markdown::every::<P>(db, reader, book, language)
    }
}
