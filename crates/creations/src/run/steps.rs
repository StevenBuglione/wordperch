use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use wordperch_creations_api::format::{Ask, Creation, Does, Kind, Look, Source, Work};
use wordperch_creations_api::library::{Assistant, Drafted, Library, Only, Reached, Row, Value, Wanted};
use wordperch_creations_api::limits;
use wordperch_creations_api::run::Stopped;

use super::points::{Env, Group, Held, Here, passes};
use super::said::raw;
use crate::kept::{visible, within};

pub(crate) struct Steps<'a, L, A> {
    pub(crate) creation: &'a Creation,
    pub(crate) library: &'a L,
    pub(crate) assistant: Option<&'a A>,
    pub(crate) asked: usize,
    pub(crate) refused: usize,
    pub(crate) fits: usize,
    pub(crate) others: Vec<Row>,
}

fn chance(day: i64, row: &Row) -> u64 {
    let own = format!("{day}/{:?}", row.values);
    own.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn grouped(rows: Vec<Rc<Row>>, by: &[String], least: i64) -> Vec<Group> {
    let mut groups: BTreeMap<Vec<Option<Value>>, Vec<Rc<Row>>> = BTreeMap::new();
    for row in rows {
        let key: Vec<Option<Value>> = by.iter().map(|field| row.get(field).cloned()).collect();
        groups.entry(key).or_default().push(row);
    }
    let enough = |rows: &Vec<Rc<Row>>| i64::try_from(rows.len()).is_ok_and(|count| count >= least);
    groups.into_values().filter(enough).map(|rows| Group { rows }).collect()
}

fn behind(env: &Env<'_>, does: &Does) -> Vec<Reached> {
    match does {
        Does::Count(of) => {
            let rows = env.each(of).into_iter().flat_map(|here| match here {
                Here::Row(row) => vec![row],
                Here::Group(group) => group.rows,
            });
            rows.flat_map(|row| row.reached.clone()).collect()
        }
        Does::Compare { left, right, .. } => {
            let mut both = env.trace(left);
            both.extend(env.trace(right));
            both
        }
        Does::Step { from, .. } => env.trace(from),
        Does::Keep { .. }
        | Does::Matching { .. }
        | Does::First { .. }
        | Does::Pick { .. }
        | Does::Group { .. }
        | Does::Ask(_) => Vec::new(),
    }
}

fn fits(ask: &Ask, drafted: &Drafted, about: &[String]) -> bool {
    drafted.len() == ask.fields.len()
        && ask.fields.iter().all(|(name, kind)| {
            drafted.get(name).is_some_and(|text| {
                let said = !text.trim().is_empty() && text.chars().count() <= limits::WORDS;
                let real = *kind != Kind::Quote || about.iter().any(|passage| passage.contains(text.as_str()));
                said && real && !text.chars().any(char::is_control)
            })
        })
}

impl<L: Library, A: Assistant> Steps<'_, L, A> {
    fn look(&self, env: &Env<'_>, look: &Look) -> Result<Vec<Rc<Row>>, Stopped> {
        let rows: Vec<Row> = if let Source::List(id) = &look.from {
            let rows = env.asked.kept.get(id).map_or_default(Vec::as_slice);
            let list = self.creation.list(id);
            list.map_or_default(|list| visible(list, rows, self.library))
        } else {
            let wanted = self.wanted(env, look)?;
            let rows = self.library.rows(&wanted);
            rows.into_iter().filter(|row| within(row, self.library)).collect()
        };
        if rows.len() > limits::LOOKED {
            return Err(Stopped::TooMuch(look.name.clone()));
        }
        let mut rows = env.kept(rows.into_iter().map(Rc::new).collect(), &look.tests)?;
        if let Some(sort) = &look.sort {
            rows.sort_by(|one, other| one.get(&sort.by).cmp(&other.get(&sort.by)));
            if sort.down {
                rows.reverse();
            }
        }
        if let Some(most) = &look.most {
            rows.truncate(env.count(most)?);
        }
        Ok(rows)
    }

    fn wanted<'b>(&self, env: &Env<'_>, look: &'b Look) -> Result<Wanted<'b>, Stopped> {
        let mut wanted = Wanted {
            source: &look.from,
            book: None,
            chapter: None,
            shelf: None,
            only: Vec::new(),
        };
        for test in &look.tests {
            wanted.only.push(Only {
                field: test.field.clone(),
                how: test.how,
                value: env.value(&test.value)?,
            });
        }
        if let Some(point) = &look.book {
            wanted.book = Some(env.text(point)?);
        }
        if let Some(point) = &look.chapter
            && let Value::Number(chapter) = env.value(point)?
        {
            wanted.chapter = Some(chapter);
        }
        if let Some(id) = &look.shelf {
            let optional = self.creation.choice(id).is_some_and(|choice| choice.optional);
            wanted.shelf = env.asked.chosen.get(id).map(raw);
            if wanted.shelf.is_none() && !optional {
                return Err(Stopped::ChooseAgain(id.clone()));
            }
        }
        Ok(wanted)
    }

    fn ask(&mut self, env: &Env<'_>, ask: &Ask) -> Result<Vec<Row>, Stopped> {
        let rows = env.rows(&ask.about);
        let texts = |row: &Rc<Row>| {
            let all = row.values.values().filter_map(|value| match value {
                Value::Text(text) => Some(text.clone()),
                Value::Number(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_) => None,
            });
            all.collect::<Vec<String>>()
        };
        let about: Vec<String> = rows.iter().flat_map(texts).collect();
        if about.is_empty() {
            return Ok(Vec::new());
        }
        let Some(assistant) = self.assistant else {
            return Err(Stopped::WouldAsk {
                letters: about.iter().map(|text| text.chars().count()).sum(),
            });
        };
        self.asked += 1;
        let drafted = assistant.rows(ask, &about).map_err(Stopped::AssistantFailed)?;
        let given = drafted.len();
        let reached: Vec<Reached> = rows.iter().flat_map(|row| row.reached.clone()).collect();
        let good = drafted.into_iter().filter(|drafted| fits(ask, drafted, &about));
        let good = self.carried(assistant, ask, good.take(ask.most).collect())?;
        let good: Vec<Row> = good
            .into_iter()
            .map(|drafted| {
                let mut row = Row {
                    values: drafted
                        .into_iter()
                        .map(|(name, text)| (name, Value::Text(text)))
                        .collect(),
                    reached: Vec::new(),
                };
                row.depends_on(&reached);
                row
            })
            .collect();
        self.refused += given - good.len();
        Ok(good)
    }

    fn carried(&mut self, assistant: &A, ask: &Ask, rows: Vec<Drafted>) -> Result<Vec<Drafted>, Stopped> {
        if rows.is_empty() || !ask.claims() {
            return Ok(rows);
        }
        self.asked += 1;
        let carried = assistant.carried(ask, &rows).map_err(Stopped::AssistantFailed)?;
        if carried.len() != rows.len() {
            return Ok(Vec::new());
        }
        let sure = rows.into_iter().zip(carried).filter(|(_, carried)| *carried);
        Ok(sure.map(|(row, _)| row).collect())
    }

    fn chosen_from(&mut self, mut rows: Vec<Rc<Row>>, count: usize) -> Held {
        self.fits = rows.len();
        let others = rows.iter().skip(count).take(limits::OTHERS);
        self.others = others.map(|row| Row::clone(row)).collect();
        rows.truncate(count);
        Held::Rows(rows)
    }

    fn work(&mut self, env: &Env<'_>, work: &Work) -> Result<Held, Stopped> {
        Ok(match &work.does {
            Does::Keep { of, tests } => Held::Rows(env.kept(env.rows(of), tests)?),
            Does::Matching {
                of,
                field,
                list,
                matching,
                wanted,
            } => {
                let inner = env.rows(list);
                let found: BTreeSet<&Value> = inner.iter().filter_map(|row| row.get(matching)).collect();
                let mut rows = env.rows(of);
                rows.retain(|row| row.get(field).is_some_and(|value| found.contains(value)) == *wanted);
                Held::Rows(rows)
            }
            Does::First { of, count } => {
                let rows = env.rows(of);
                self.chosen_from(rows, env.count(count)?)
            }
            Does::Pick { of, count } => {
                let mut rows = env.rows(of);
                rows.sort_by_cached_key(|row| chance(env.asked.today, row));
                self.chosen_from(rows, env.count(count)?)
            }
            Does::Group { of, by, least } => Held::Groups(grouped(env.rows(of), by, *least)),
            Does::Count(of) => Held::Number(i64::try_from(env.each(of).len()).unwrap_or(i64::MAX)),
            Does::Compare { left, how, right } => Held::YesNo(passes(&env.value(left)?, *how, &env.value(right)?)),
            Does::Step { from, along } => {
                let from = env.value(from)?;
                let next = along
                    .iter()
                    .find(|step| Value::Number(**step) > from)
                    .or_else(|| along.last());
                Held::Number(next.copied().unwrap_or(0))
            }
            Does::Ask(ask) => Held::Rows(self.ask(env, ask)?.into_iter().map(Rc::new).collect()),
        })
    }

    pub(crate) fn all(&mut self, env: &mut Env<'_>, looks: &[Look], works: &[Work]) -> Result<(), Stopped> {
        for look in looks {
            let rows = self.look(env, look)?;
            Rc::make_mut(&mut env.values).insert(look.name.clone(), Held::Rows(rows));
        }
        for work in works {
            let held = self.work(env, work)?;
            let behind = behind(env, &work.does);
            Rc::make_mut(&mut env.traces).insert(work.name.clone(), behind);
            Rc::make_mut(&mut env.values).insert(work.name.clone(), held);
        }
        Ok(())
    }
}
