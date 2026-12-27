#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Quote,
    Number,
    Date,
    YesNo,
    Book,
    Chapter,
}

impl Kind {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "text" => Self::Text,
            "quote" => Self::Quote,
            "number" => Self::Number,
            "date" => Self::Date,
            "yes-no" => Self::YesNo,
            "book" => Self::Book,
            "chapter" => Self::Chapter,
            _ => return None,
        })
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Quote => "words from the book",
            Self::Number => "a number",
            Self::Date => "a day",
            Self::YesNo => "yes or no",
            Self::Book => "a book",
            Self::Chapter => "a chapter",
        }
    }

    pub fn takes(self, given: Self) -> bool {
        self == given || (self == Self::Text && given == Self::Quote)
    }
}

pub type Fields = Vec<(String, Kind)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    Book,
    Shelf,
    Collection,
    OwnCollection,
    Connection,
    Minutes,
    Number,
    Lines,
    Weekday,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    Number(i64),
    Word(String),
}

#[derive(Debug, Clone)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub kind: ChoiceKind,
    pub optional: bool,
    pub start: Option<Start>,
    pub least: Option<i64>,
    pub most: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct List {
    pub id: String,
    pub label: String,
    pub fields: Fields,
    pub once: Vec<String>,
    pub most: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Said(String),
    Slot(Point),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Point {
    Words(Vec<Piece>),
    Number(i64),
    YesNo(bool),
    Choice(String),
    Event(String),
    Row(String),
    Typed(String),
    Value(String),
    Today,
    DaysFromToday(Box<Point>),
    OpenBook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Is,
    IsNot,
    AtLeast,
    AtMost,
}

#[derive(Debug, Clone)]
pub struct Test {
    pub field: String,
    pub how: How,
    pub value: Point,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Books,
    Highlights,
    Notes,
    Words,
    Chapters,
    People,
    Places,
    Passages,
    List(String),
}

#[derive(Debug, Clone)]
pub struct Sort {
    pub by: String,
    pub down: bool,
}

#[derive(Debug, Clone)]
pub struct Look {
    pub name: String,
    pub from: Source,
    pub book: Option<Point>,
    pub chapter: Option<Point>,
    pub shelf: Option<String>,
    pub tests: Vec<Test>,
    pub sort: Option<Sort>,
    pub most: Option<Point>,
}

#[derive(Debug, Clone)]
pub struct Ask {
    pub about: String,
    pub want: String,
    pub fields: Fields,
    pub most: usize,
}

impl Ask {
    pub fn claims(&self) -> bool {
        let has = |wanted: Kind| self.fields.iter().any(|(_, kind)| *kind == wanted);
        has(Kind::Text) && has(Kind::Quote)
    }
}

#[derive(Debug, Clone)]
pub enum Does {
    Keep {
        of: String,
        tests: Vec<Test>,
    },
    Matching {
        of: String,
        field: String,
        list: String,
        matching: String,
        wanted: bool,
    },
    First {
        of: String,
        count: Point,
    },
    Pick {
        of: String,
        count: Point,
    },
    Group {
        of: String,
        by: Vec<String>,
        least: i64,
    },
    Count(String),
    Compare {
        left: Point,
        how: How,
        right: Point,
    },
    Step {
        from: Point,
        along: Vec<i64>,
    },
    Ask(Ask),
}

#[derive(Debug, Clone)]
pub struct Work {
    pub name: String,
    pub does: Does,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Every {
    Day,
    Week,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    Time {
        every: Every,
        day: Option<Point>,
        at: String,
    },
    Event {
        kind: String,
        book: Option<String>,
    },
    Press {
        label: String,
        on: Option<String>,
        typed: Vec<(String, String)>,
    },
}

pub type Filled = Vec<(String, Point)>;

#[derive(Debug, Clone)]
pub enum Deed {
    Put { list: String, row: Filled },
    Set { list: String, row: Filled },
    Message { text: Point },
    Join { books: String, keep: Point },
    Shelve { shelf: String, book: Point },
    Write { book: Point, lines: String },
    Send { to: String, text: Point },
}

#[derive(Debug, Clone)]
pub struct Then {
    pub each: Option<String>,
    pub only_if: Option<String>,
    pub does: Deed,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub id: String,
    pub when: Vec<When>,
    pub look: Vec<Look>,
    pub work: Vec<Work>,
    pub then: Vec<Then>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Home,
    Page,
    BookPage,
    ChapterEnd,
    TvPause,
}

#[derive(Debug, Clone)]
pub enum Draws {
    Book {
        book: Point,
        note: Option<Point>,
        buttons: Vec<String>,
    },
    Person {
        name: Point,
        line: Point,
        aside: Option<Point>,
        words: Option<Point>,
    },
    Quote(Point),
    Row {
        label: Point,
        value: Point,
    },
    Card {
        front: Point,
        back: Point,
        quote: Option<Point>,
        buttons: Vec<String>,
    },
    Covers {
        books: String,
        numbered: bool,
    },
    Path {
        stops: String,
        name: String,
        line: String,
    },
    Section {
        title: Point,
        parts: Vec<Part>,
    },
    Button(String),
    Form(String),
}

#[derive(Debug, Clone)]
pub struct Part {
    pub each: Option<String>,
    pub draws: Draws,
}

#[derive(Debug, Clone)]
pub struct Show {
    pub at: Place,
    pub book: Option<String>,
    pub look: Vec<Look>,
    pub work: Vec<Work>,
    pub parts: Vec<Part>,
    pub empty: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Creation {
    pub name: String,
    pub icon: String,
    pub choices: Vec<Choice>,
    pub lists: Vec<List>,
    pub rules: Vec<Rule>,
    pub shows: Vec<Show>,
}

impl Creation {
    pub fn choice(&self, id: &str) -> Option<&Choice> {
        self.choices.iter().find(|choice| choice.id == id)
    }

    pub fn list(&self, id: &str) -> Option<&List> {
        self.lists.iter().find(|list| list.id == id)
    }

    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|rule| rule.id == id)
    }
}
