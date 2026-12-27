use wordperch_creations_api::format::{Ask, Creation, Draws, Part, Place, When};
use wordperch_creations_api::library::{Assistant, Drafted, Library, Value};
use wordperch_creations_api::limits;
use wordperch_creations_api::run::{Asked, Screen, Shown, Stopped};

use super::chosen_still_there;
use super::points::{Env, Held};
use super::said::raw;
use super::steps::Steps;

#[derive(Debug)]
struct Nobody;

impl Assistant for Nobody {
    fn carried(&self, _: &Ask, _: &[Drafted]) -> Result<Vec<bool>, String> {
        Ok(Vec::new())
    }

    fn rows(&self, _: &Ask, _: &[String]) -> Result<Vec<Drafted>, String> {
        Err("Looking never asks.".to_owned())
    }
}

struct Drawing<'a> {
    creation: &'a Creation,
    drawn: usize,
}

impl Drawing<'_> {
    fn typed(&self, id: &str) -> Vec<String> {
        let whens = self.creation.rule(id).map_or_default(|rule| rule.when.as_slice());
        let labels = whens.iter().flat_map(|when| match when {
            When::Press { typed, .. } => typed.iter().map(|(_, label)| label.clone()).collect(),
            When::Time { .. } | When::Event { .. } => Vec::new(),
        });
        labels.collect()
    }

    fn one(&mut self, env: &Env<'_>, draws: &Draws) -> Result<Shown, Stopped> {
        let maybe = |point: &Option<_>| point.as_ref().map(|point| env.text(point)).transpose();
        Ok(match draws {
            Draws::Book { book, note, buttons } => Shown::Book {
                book: env.text(book)?,
                note: maybe(note)?,
                buttons: buttons.clone(),
            },
            Draws::Person {
                name,
                line,
                aside,
                words,
            } => Shown::Person {
                name: env.text(name)?,
                line: env.text(line)?,
                aside: maybe(aside)?,
                words: maybe(words)?,
            },
            Draws::Quote(text) => Shown::Quote {
                text: env.text(text)?,
                book: env.book(),
            },
            Draws::Row { label, value } => Shown::Row {
                label: env.text(label)?,
                value: env.text(value)?,
            },
            Draws::Card {
                front,
                back,
                quote,
                buttons,
            } => Shown::Card {
                front: env.text(front)?,
                back: env.text(back)?,
                quote: maybe(quote)?,
                buttons: buttons.clone(),
            },
            Draws::Covers { books, numbered } => {
                let rows = env.rows(books);
                let books = rows.iter().filter_map(|row| row.get("book")).map(raw);
                Shown::Covers {
                    books: books.take(limits::SHOWN).collect(),
                    numbered: *numbered,
                }
            }
            Draws::Path { stops, name, line } => {
                let rows = env.rows(stops);
                let field = |row: &wordperch_creations_api::library::Row, name: &str| row.get(name).map_or_default(raw);
                Shown::Path(rows.iter().map(|row| (field(row, name), field(row, line))).collect())
            }
            Draws::Section { title, parts } => Shown::Section {
                title: env.text(title)?,
                parts: self.every(env, parts)?,
            },
            Draws::Button(id) => Shown::Button(id.clone()),
            Draws::Form(id) => Shown::Form {
                press: id.clone(),
                fields: self.typed(id),
            },
        })
    }

    fn every(&mut self, env: &Env<'_>, parts: &[Part]) -> Result<Vec<Shown>, Stopped> {
        let mut shown = Vec::new();
        for part in parts {
            let Some(name) = &part.each else {
                shown.push(self.one(env, &part.draws)?);
                continue;
            };
            let all = env.each(name);
            let left = limits::SHOWN.saturating_sub(self.drawn);
            self.drawn += all.len();
            for here in all.into_iter().take(left) {
                shown.push(self.one(&env.inside(here), &part.draws)?);
            }
        }
        Ok(shown)
    }
}

fn nothing_found(env: &Env<'_>) -> bool {
    env.values.values().all(|held| match held {
        Held::Rows(rows) => rows.is_empty(),
        Held::Groups(groups) => groups.is_empty(),
        Held::Number(_) | Held::YesNo(_) => true,
    })
}

pub(crate) fn show<L: Library>(
    creation: &Creation,
    at: Place,
    asked: &Asked<'_>,
    library: &L,
) -> Result<Vec<Shown>, Stopped> {
    if asked.screen == (Screen::SharedTv { agreed: false }) {
        return Ok(Vec::new());
    }
    chosen_still_there(creation, asked, library)?;
    let mut shown = Vec::new();
    for show in creation.shows.iter().filter(|show| show.at == at) {
        let own = show.book.as_ref().and_then(|id| asked.chosen.get(id));
        let open = asked.open_book.clone().map(Value::Book);
        if at != Place::Page && own.is_some() && open.as_ref() != own {
            continue;
        }
        let mut env = Env::of(asked);
        let mut steps = Steps::<'_, L, Nobody> {
            creation,
            library,
            assistant: None,
            asked: 0,
            refused: 0,
            fits: 0,
            others: Vec::new(),
        };
        steps.all(&mut env, &show.look, &show.work)?;
        match &show.empty {
            Some(words) if last_is_empty(&env, show) => {
                shown.push(Shown::Empty(words.clone()));
                let mut drawing = Drawing { creation, drawn: 0 };
                for part in show.parts.iter().filter(|part| matches!(part.draws, Draws::Button(_))) {
                    shown.push(drawing.one(&env, &part.draws)?);
                }
            }
            Some(_) | None => shown.extend(Drawing { creation, drawn: 0 }.every(&env, &show.parts)?),
        }
    }
    Ok(shown)
}

fn last_is_empty(env: &Env<'_>, show: &wordperch_creations_api::format::Show) -> bool {
    let last = show
        .work
        .last()
        .map(|work| &work.name)
        .or_else(|| show.look.last().map(|look| &look.name));
    let last = last.and_then(|name| env.values.get(name));
    match last {
        Some(Held::Rows(rows)) => rows.is_empty(),
        Some(Held::Groups(groups)) => groups.is_empty(),
        Some(Held::Number(_) | Held::YesNo(_)) | None => nothing_found(env),
    }
}
