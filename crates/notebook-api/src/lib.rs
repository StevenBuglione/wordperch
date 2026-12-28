use workspace_hack as _;

mod change;
#[cfg(feature = "contract")]
pub mod contract;
mod diary;
mod pair;
mod ports;
mod quiet;
mod recall;
mod tidy;
mod way;
mod whole;
mod writing;

pub use change::{Applied, Draft, Edits, NewPage, Operation, Outcome, PageEdit, Place, Step};
pub use diary::{Diary, DiaryEntry, DiaryKept, DiaryLine, DiaryPlace, DiaryState, DiaryWish};
pub use pair::{OtherLine, Pair, Side};
pub use ports::{Asked, NotedBook, Ports, Spot};
pub use quiet::{
    Asks, Choice, ComesBack, Offered, Passed, QUESTION_GONE, Settled, Unsettled, Wonder, Wondered, Wonders,
};
pub use recall::{Recall, Recalled};
pub use tidy::{
    Asking, Excerpt, KnownBlock, KnownPage, OpenQuestion, Packet, Passage, Reading, StorySoFar, Tidied, Tidying,
};
pub use way::{Eyes, Goal, Keeper, KeptRule, LAYOUTS, PLAIN, Reworked, RuleWish, Trying};
pub use whole::{ElsewhereNote, KeptNote, Whole};
pub use writing::{Beside, Line, LineKind, Tweak, Wish, Writing};

use serde_json::Value;
use wordperch_contract::types::{
    BookJournal, NotePage, NotePageChanged, NotePageHistory, NotePageUndone, NotePages, NotePair, NoteScrap,
    NotebookHome, NotebookWay,
};
use wordperch_core::db::Db;
use wordperch_core::language::Language;

pub const CHANGED: &str = "notebook_changed";
pub const PAGE_LINK: &str = "wordperch:page/";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub q: Option<String>,
    pub book: Option<String>,
    pub kind: Option<String>,
    pub before: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markdown {
    pub title: String,
    pub file: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restored {
    pub added: i32,
    pub already_here: i32,
}

pub trait Notebook<D: Db> {
    fn home<P: Ports<D>>(db: &D::Conn, reader: &str, now: i64, language: Language) -> Result<NotebookHome, D::Failure>;
    fn pages<P: Ports<D>>(db: &D::Conn, reader: &str, search: &Search) -> Result<NotePages, D::Failure>;
    fn page(db: &D::Conn, reader: &str, page: &str) -> Result<NotePage, D::Failure>;
    fn history(db: &D::Conn, reader: &str, page: &str, before: Option<i64>) -> Result<NotePageHistory, D::Failure>;
    fn journal<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        before: Option<&str>,
    ) -> Result<BookJournal, D::Failure>;
    fn markdown<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        page: &str,
        language: Language,
    ) -> Result<Markdown, D::Failure>;

    fn apply<P: Ports<D>>(db: &D::Conn, reader: &str, edits: &Edits, now: i64) -> Result<Outcome, D::Failure>;
    fn answer(db: &D::Conn, reader: &str, applied: &Applied) -> Result<NotePageChanged, D::Failure>;
    fn undo(db: &D::Conn, reader: &str, change: &str, now: i64) -> Result<NotePageUndone, D::Failure>;

    fn readable<P: Ports<D>>(db: &D::Conn, reader: &str, page: &str) -> Result<NotePage, D::Failure>;
    fn recalled<P: Ports<D>>(db: &D::Conn, reader: &str, recall: &Recall) -> Result<Vec<Recalled>, D::Failure>;
    fn pairs<P: Ports<D>>(db: &D::Conn, reader: &str, page: &str) -> Result<Vec<NotePair>, D::Failure>;
    fn remove_pair(db: &D::Conn, reader: &str, pair: &str, now: i64) -> Result<Vec<String>, D::Failure>;
    fn scraps<P: Ports<D>>(db: &D::Conn, reader: &str, book: &str) -> Result<Vec<NoteScrap>, D::Failure>;

    fn diary(db: &D::Conn, reader: &str, page: &str) -> Result<Diary, D::Failure>;
    fn has_room_for_a_page(db: &D::Conn, reader: &str) -> Result<bool, D::Failure>;
    fn write_in_diary<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        wish: &DiaryWish<'_>,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn take_from_diary(db: &D::Conn, reader: &str, entry: &str, now: i64) -> Result<bool, D::Failure>;

    fn forget_diary<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        now: i64,
    ) -> Result<Vec<(String, i64)>, D::Failure>;

    fn drafted<P: Ports<D>>(db: &D::Conn, reader: &str, writing: &Writing) -> Result<Edits, D::Failure>;
    fn last_written(db: &D::Conn, reader: &str, page: Option<&str>, since: i64) -> Result<Option<String>, D::Failure>;

    fn new_scraps<P: Ports<D>>(db: &D::Conn, reader: &str, book: &str, now: i64) -> Result<Vec<NoteScrap>, D::Failure>;
    fn packet<P: Ports<D>>(db: &D::Conn, reader: &str, book: &str, now: i64) -> Result<Option<Packet>, D::Failure>;
    fn asking(packet: &Packet) -> Asking;
    fn judged(packet: &Packet, answer: &Value) -> Result<Option<Tidying>, &'static str>;
    fn tidy<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        packet: &Packet,
        tidying: &Tidying,
        now: i64,
    ) -> Result<Tidied, D::Failure>;

    fn chapter_question<P: Ports<D>>(db: &D::Conn, reader: &str, book: &str) -> Result<Option<Offered>, D::Failure>;
    fn answer_chapter_question<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        question: &str,
        choice: Option<u8>,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn chapter_question_shown<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        question: &str,
        operation: &str,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn chapter_questions_passed_over(db: &D::Conn, reader: &str) -> Result<bool, D::Failure>;
    fn start_counting_chapter_questions_again(db: &D::Conn, reader: &str) -> Result<(), D::Failure>;

    fn whole<P: Ports<D>>(db: &D::Conn, reader: &str, book: &str, finished: i64) -> Result<Option<Whole>, D::Failure>;
    fn asking_whole(whole: &Whole) -> Asking;
    fn judged_whole(whole: &Whole, answer: &Value) -> Result<Option<Tidying>, &'static str>;
    fn save_whole<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        whole: &Whole,
        written: &Tidying,
        now: i64,
    ) -> Result<Tidied, D::Failure>;

    fn way<P: Ports<D>>(db: &D::Conn, reader: &str, eyes: Eyes) -> Result<NotebookWay, D::Failure>;
    fn choose_layout(db: &D::Conn, reader: &str, layout: &str, now: i64) -> Result<(), D::Failure>;
    fn add_rule<P: Ports<D>>(db: &D::Conn, reader: &str, rule: &RuleWish, now: i64) -> Result<String, D::Failure>;
    fn change_rule<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        id: &str,
        rule: &RuleWish,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn remove_rule(db: &D::Conn, reader: &str, id: &str) -> Result<(), D::Failure>;
    fn trying<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        page: &str,
        goal: &Goal,
        operation: &str,
    ) -> Result<Trying, D::Failure>;
    fn begin_trial(db: &D::Conn, reader: &str, trying: &Trying, now: i64) -> Result<(), D::Failure>;
    fn begun_trial(db: &D::Conn, reader: &str, operation: &str) -> Result<Option<(String, Goal)>, D::Failure>;
    fn trial_lines(trying: &Trying) -> Vec<String>;
    fn asking_trial(trying: &Trying) -> Asking;
    fn judged_trial(trying: &Trying, answer: &Value) -> Result<Vec<Reworked>, &'static str>;
    fn save_trial<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        trying: &Trying,
        lines: &[Reworked],
        turn: Option<&str>,
        now: i64,
    ) -> Result<Tidied, D::Failure>;
    fn keep_trial<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        by: Keeper<'_>,
        now: i64,
    ) -> Result<Option<Applied>, D::Failure>;
    fn leave_trial(db: &D::Conn, reader: &str) -> Result<(), D::Failure>;

    fn forget_tidied<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        now: i64,
    ) -> Result<Vec<(String, i64)>, D::Failure>;
    fn export<P: Ports<D>>(db: &D::Conn, reader: &str, book: Option<&str>) -> Result<Value, D::Failure>;
    fn restore(db: &D::Conn, reader: &str, exported: &Value) -> Result<Restored, D::Failure>;
    fn exported_markdown<P: Ports<D>>(
        db: &D::Conn,
        reader: &str,
        book: Option<&str>,
        language: Language,
    ) -> Result<Vec<Markdown>, D::Failure>;
}
