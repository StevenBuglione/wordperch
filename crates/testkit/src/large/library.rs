use std::collections::{HashMap, HashSet};

use super::names::{FAMILY, GIVEN, OTHER_SCRIPTS, PLACES, WORDS};

pub const TEEN: i32 = 9;
pub const MATURE: i32 = 13;
const WRITERS: usize = 2400;
const FINISHED_EVERY: i32 = 131;
const STARTED_EVERY: i32 = 397;
const FIRST_BOOK: i32 = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    pub id: i32,
    pub title: String,
    pub number: Option<i32>,
    pub writer: usize,
    pub age: i32,
    pub pages: i32,
    pub read: i32,
    pub revision: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub id: i32,
    pub section: i32,
    pub name: String,
    pub created: String,
    pub changed: String,
    pub books: Vec<Book>,
    pub cover: bool,
    pub rated: Option<i32>,
}

impl Series {
    #[must_use]
    pub fn rating(&self) -> i32 {
        self.rated
            .unwrap_or_else(|| self.books.iter().map(|b| b.age).max().unwrap_or(0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    pub writers: Vec<String>,
    pub series: Vec<Series>,
    by_id: HashMap<i32, usize>,
    by_book: HashMap<i32, i32>,
    hidden: HashSet<i32>,
}

struct Dice(u64);

impl Dice {
    const fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        let limit = u64::try_from(limit).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.roll() % limit).unwrap_or(0)
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        let at = self.below(from.len());
        from.get(at).copied().unwrap_or_default()
    }

    fn mostly_low(&mut self, limit: usize) -> usize {
        let highest = self.below(limit) + 1;
        let high = self.below(highest) + 1;
        self.below(high)
    }
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn plain_title(dice: &mut Dice) -> String {
    let first = capital(dice.pick(&WORDS));
    match dice.below(4) {
        0 => format!("The {first} {}", dice.pick(&PLACES)),
        1 => format!("{first} of {}", dice.pick(&PLACES)),
        2 => format!("A {first} in {}", dice.pick(&PLACES)),
        _ => format!("{first} {}", capital(dice.pick(&WORDS))),
    }
}

fn title(dice: &mut Dice, earlier: &[Series]) -> String {
    match dice.below(100) {
        0..=2 if !earlier.is_empty() => {
            let at = dice.below(earlier.len());
            earlier.get(at).map_or_default(|s| s.name.clone())
        }
        3..=4 => {
            let start = plain_title(dice);
            let middle: Vec<&str> = (0..12).map(|_| dice.pick(&WORDS)).collect();
            format!("{start}: {} and the {}", middle.join(" "), dice.pick(&WORDS))
        }
        5..=9 => format!("{} {}", dice.pick(&OTHER_SCRIPTS), dice.pick(&OTHER_SCRIPTS)),
        _ => plain_title(dice),
    }
}

fn roman(mut left: i32) -> String {
    let mut out = String::new();
    for (value, letters) in [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while left >= value {
            out.push_str(letters);
            left -= value;
        }
    }
    out
}

fn day(id: i32) -> String {
    let days = id * 37 % 3360;
    format!(
        "{}-{:02}-{:02}T00:00:00",
        2016 + days / 336,
        1 + days % 336 / 28,
        1 + days % 28
    )
}

fn writers(dice: &mut Dice) -> Vec<String> {
    (0..WRITERS)
        .map(|n| {
            let (given, family) = (dice.pick(&GIVEN), dice.pick(&FAMILY));
            if n % 7 == 0 {
                format!("{given} {family}-{}", dice.pick(&FAMILY))
            } else {
                format!("{given} {family}")
            }
        })
        .collect()
}

impl Library {
    #[must_use]
    pub fn generate(books: usize, seed: u64) -> Self {
        let mut dice = Dice(seed);
        let mut library = Self {
            writers: writers(&mut dice),
            series: Vec::new(),
            by_id: HashMap::new(),
            by_book: HashMap::new(),
            hidden: HashSet::new(),
        };
        let (mut made, mut next_book) = (0, FIRST_BOOK);
        let mut id = 1;
        while made < books {
            let wanted = if dice.chance(55) { 1 } else { 2 + dice.mostly_low(13) };
            let size = wanted.min(books - made);
            let series = library.make(&mut dice, id, size, next_book);
            made += size;
            next_book += i32::try_from(size).unwrap_or(0);
            id += 1;
            library.add(series);
        }
        library
    }

    fn make(&self, dice: &mut Dice, id: i32, size: usize, first: i32) -> Series {
        let name = title(dice, &self.series);
        let author = dice.mostly_low(WRITERS);
        let age = match dice.below(100) {
            0..=5 => MATURE,
            6..=20 => TEEN,
            _ => 0,
        };
        let mut number = 0;
        let books = (first..)
            .take(size)
            .map(|book| {
                number += if dice.chance(8) { 2 } else { 1 };
                let pages = 80 + i32::try_from(dice.below(600)).unwrap_or(0);
                Book {
                    id: book,
                    title: if size == 1 {
                        name.clone()
                    } else {
                        format!("{name} {}", roman(number))
                    },
                    number: (size > 1).then_some(number),
                    writer: if dice.chance(90) {
                        author
                    } else {
                        dice.mostly_low(WRITERS)
                    },
                    age,
                    pages,
                    read: if book % FINISHED_EVERY == 0 {
                        pages
                    } else if book % STARTED_EVERY == 0 {
                        pages / 3
                    } else {
                        0
                    },
                    revision: 0,
                }
            })
            .collect();
        let created = day(id);
        Series {
            id,
            section: if dice.chance(85) { 1 } else { 2 },
            name,
            changed: created.clone(),
            created,
            books,
            cover: !dice.chance(10),
            rated: None,
        }
    }

    fn add(&mut self, series: Series) {
        self.by_book.extend(series.books.iter().map(|b| (b.id, series.id)));
        self.by_id.insert(series.id, self.series.len());
        self.series.push(series);
    }

    #[must_use]
    pub fn books(&self) -> usize {
        self.listed().map(|s| s.books.len()).sum()
    }

    pub fn listed(&self) -> impl Iterator<Item = &Series> {
        self.series.iter().filter(|s| !self.hidden.contains(&s.id))
    }

    #[must_use]
    pub fn series(&self, id: i32) -> Option<&Series> {
        self.series
            .get(*self.by_id.get(&id)?)
            .filter(|s| !self.hidden.contains(&s.id))
    }

    #[must_use]
    pub fn series_of(&self, book: i32) -> Option<(&Series, &Book)> {
        let series = self.series(*self.by_book.get(&book)?)?;
        Some((series, series.books.iter().find(|b| b.id == book)?))
    }

    fn edit(&mut self, id: i32, at: &str, change: impl FnOnce(&mut Series)) {
        if let Some(series) = self.by_id.get(&id).and_then(|place| self.series.get_mut(*place)) {
            change(series);
            at.clone_into(&mut series.changed);
        }
    }

    pub fn hide(&mut self, id: i32) {
        self.hidden.insert(id);
    }

    pub fn rename(&mut self, id: i32, name: &str, at: &str) {
        self.edit(id, at, |series| name.clone_into(&mut series.name));
    }

    pub fn revise(&mut self, id: i32, at: &str) {
        self.edit(id, at, |series| {
            for book in &mut series.books {
                book.revision += 1;
            }
        });
    }

    pub fn revise_first(&mut self, count: usize, at: &str) -> usize {
        let ids: Vec<i32> = self.listed().map(|s| s.id).take(count).collect();
        for id in &ids {
            self.revise(*id, at);
        }
        ids.len()
    }

    pub fn start_every(&mut self, step: usize) {
        for book in self.series.iter_mut().flat_map(|s| &mut s.books).step_by(step) {
            book.read = book.pages / 3;
        }
    }

    pub fn remove_book(&mut self, book: i32, at: &str) {
        if let Some(id) = self.by_book.remove(&book) {
            self.edit(id, at, |series| series.books.retain(|b| b.id != book));
        }
    }

    pub fn add_book(&mut self, id: i32, title: &str, at: &str) -> i32 {
        let book = self.by_book.keys().max().copied().unwrap_or(FIRST_BOOK) + 1;
        self.edit(id, at, |series| {
            let last = series.books.iter().filter_map(|b| b.number).max().unwrap_or(1);
            series.books.push(Book {
                id: book,
                title: title.to_owned(),
                number: Some(last + 1),
                writer: series.books.first().map_or(0, |b| b.writer),
                age: 0,
                pages: 120,
                read: 0,
                revision: 0,
            });
        });
        self.by_book.insert(book, id);
        book
    }

    pub fn add_first_book(&mut self, id: i32, title: &str, at: &str) -> i32 {
        let book = self.add_book(id, title, at);
        self.edit(id, at, |series| {
            series.books.rotate_right(1);
            for (book, number) in series.books.iter_mut().zip(1..) {
                book.number = Some(number);
            }
        });
        book
    }

    pub fn add_series(&mut self, name: &str, at: &str) -> i32 {
        let id = self.series.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.add(Series {
            id,
            section: 1,
            name: name.to_owned(),
            created: at.to_owned(),
            changed: at.to_owned(),
            books: Vec::new(),
            cover: true,
            rated: None,
        });
        self.add_book(id, name, at);
        self.edit(id, at, |series| {
            for book in &mut series.books {
                book.number = None;
            }
        });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_seed_makes_one_library() {
        assert_eq!(Library::generate(2_000, 77), Library::generate(2_000, 77));
        assert_ne!(Library::generate(2_000, 77).series, Library::generate(2_000, 78).series);
    }

    #[test]
    fn a_large_library_holds_every_hard_case() {
        let library = Library::generate(20_000, 77);
        assert_eq!(library.books(), 20_000);
        let names: HashSet<&str> = library.series.iter().map(|s| s.name.as_str()).collect();
        let count = |test: &dyn Fn(&Series) -> bool| library.series.iter().filter(|s| test(s)).count();
        let share = |found: usize| found * 1000 / library.series.len();
        assert!(library.series.len() - names.len() > 100, "titles repeat");
        assert!(share(count(&|s| s.name.chars().count() > 80)) >= 10, "long titles");
        assert!(share(count(&|s| !s.name.is_ascii())) >= 30, "other scripts");
        assert!(share(count(&|s| !s.cover)) >= 70, "missing covers");
        assert!(share(count(&|s| s.section == 2)) >= 100, "a second library");
        assert!(
            count(&|s| s.books.windows(2).any(|pair| {
                let [a, b] = pair else { return false };
                b.number.unwrap_or(0) - a.number.unwrap_or(0) > 1
            })) > 100,
            "series skip numbers"
        );
        let ages = |age| {
            library
                .series
                .iter()
                .flat_map(|s| &s.books)
                .filter(|b| b.age == age)
                .count()
        };
        assert!(ages(MATURE) > 800 && ages(TEEN) > 2_000, "rated books");
    }
}
