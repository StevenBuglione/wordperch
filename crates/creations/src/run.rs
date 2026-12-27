pub(crate) mod points;
mod said;
mod show;
mod steps;

pub(crate) use show::show;

use wordperch_creations_api::format::{Creation, Deed, Rule, Then, When};
use wordperch_creations_api::library::{Assistant, Library, Row, Value};
use wordperch_creations_api::run::{Asked, Because, Change, Ran, Stopped};

use points::{Env, Held, Here};
use said::raw;
use steps::Steps;

fn chosen_still_there<L: Library>(creation: &Creation, asked: &Asked<'_>, library: &L) -> Result<(), Stopped> {
    for choice in &creation.choices {
        let gone = match asked.chosen.get(&choice.id) {
            Some(chosen) => !library.still_there(choice.kind, chosen),
            None => !choice.optional,
        };
        if gone {
            return Err(Stopped::ChooseAgain(choice.id.clone()));
        }
    }
    Ok(())
}

fn other_book(rule: &Rule, asked: &Asked<'_>) -> bool {
    let Because::Event(event) = &asked.because else {
        return false;
    };
    let wanted = rule.when.iter().find_map(|when| match when {
        When::Event { book, .. } => book.as_ref(),
        When::Time { .. } | When::Press { .. } => None,
    });
    wanted.is_some_and(|id| asked.chosen.get(id) != event.get("book"))
}

fn joined(env: &Env<'_>, books: &str, keep: &str) -> Vec<String> {
    let rows = env.rows(books);
    let ids = rows.iter().filter_map(|row| row.get("book")).map(raw);
    ids.filter(|id| id != keep).collect()
}

fn deed(env: &Env<'_>, does: &Deed) -> Result<Option<Change>, Stopped> {
    Ok(match does {
        Deed::Put { list, row } => Some(Change::Put {
            list: list.clone(),
            row: env.filled(row, Row::default())?,
        }),
        Deed::Set { list, row } => {
            let Some(Here::Row(before)) = env.here.clone() else {
                return Ok(None);
            };
            Some(Change::Set {
                list: list.clone(),
                after: env.filled(row, Row::clone(&before))?,
                before: Row::clone(&before),
            })
        }
        Deed::Message { .. } if matches!(env.asked.because, Because::Press(_)) => None,
        Deed::Message { text } => Some(Change::Message {
            text: env.text(text)?,
            book: env.book(),
        }),
        Deed::Join { books, keep } => {
            let keep = env.text(keep)?;
            let books = joined(env, books, &keep);
            (!books.is_empty()).then_some(Change::Join { keep, books })
        }
        Deed::Shelve { shelf, book } => Some(Change::Shelve {
            shelf: env.asked.chosen.get(shelf).map_or_default(raw),
            book: env.text(book)?,
        }),
        Deed::Write { book, lines } => Some(Change::Write {
            book: env.text(book)?,
            lines: match env.asked.chosen.get(lines) {
                Some(Value::Number(lines)) => usize::try_from(*lines).unwrap_or(0),
                _ => 0,
            },
        }),
        Deed::Send { to, text } => Some(Change::Send {
            to: env.asked.chosen.get(to).map_or_default(raw),
            text: env.text(text)?,
        }),
    })
}

fn then(env: &Env<'_>, then: &Then, changes: &mut Vec<Change>) -> Result<(), Stopped> {
    if let Some(name) = &then.only_if
        && !matches!(env.values.get(name), Some(Held::YesNo(true)))
    {
        return Ok(());
    }
    let Some(name) = &then.each else {
        changes.extend(deed(env, &then.does)?);
        return Ok(());
    };
    for here in env.each(name) {
        changes.extend(deed(&env.inside(here), &then.does)?);
    }
    Ok(())
}

pub(crate) fn run<L: Library, A: Assistant>(
    creation: &Creation,
    rule: &str,
    asked: &Asked<'_>,
    library: &L,
    assistant: Option<&A>,
) -> Result<Ran, Stopped> {
    let rule = creation
        .rule(rule)
        .ok_or_else(|| Stopped::NoSuchPart(rule.to_owned()))?;
    chosen_still_there(creation, asked, library)?;
    if other_book(rule, asked) {
        return Ok(Ran::default());
    }
    let mut steps = Steps {
        creation,
        library,
        assistant,
        asked: 0,
        refused: 0,
        fits: 0,
        others: Vec::new(),
    };
    let mut env = Env::of(asked);
    steps.all(&mut env, &rule.look, &rule.work)?;
    let mut ran = Ran::default();
    for one in &rule.then {
        then(&env, one, &mut ran.changes)?;
    }
    ran.asked = steps.asked;
    ran.refused = steps.refused;
    ran.fits = steps.fits;
    ran.others = steps.others;
    Ok(ran)
}

pub(crate) fn starts(creation: &Creation) -> std::collections::BTreeMap<String, Value> {
    use wordperch_creations_api::format::Start;
    let given = creation.choices.iter().filter_map(|choice| {
        let start = match choice.start.as_ref()? {
            Start::Number(number) => Value::Number(*number),
            Start::Word(word) => Value::Text(word.clone()),
        };
        Some((choice.id.clone(), start))
    });
    given.collect()
}
