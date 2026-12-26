use std::collections::BTreeMap;

use wordperch_creations_api::format::{Filled, How, Piece, Point, Test};
use wordperch_creations_api::library::{Reached, Row, Value};
use wordperch_creations_api::run::{Asked, Because, Stopped};

#[derive(Debug, Clone)]
pub(crate) struct Group {
    pub(crate) rows: Vec<Row>,
}

#[derive(Debug, Clone)]
pub(crate) enum Held {
    Rows(Vec<Row>),
    Groups(Vec<Group>),
    Number(i64),
    YesNo(bool),
}

#[derive(Debug, Clone)]
pub(crate) enum Here {
    Row(Row),
    Group(Group),
}

#[derive(Debug)]
pub(crate) struct Env<'a> {
    pub(crate) asked: &'a Asked<'a>,
    pub(crate) values: BTreeMap<String, Held>,
    pub(crate) traces: BTreeMap<String, Vec<Reached>>,
    pub(crate) here: Option<Here>,
}

fn civil(day: i64) -> String {
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{date:02}")
}

pub(crate) fn words(value: &Value) -> String {
    match value {
        Value::Text(text) | Value::Book(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Day(day) => civil(*day),
        Value::YesNo(yes) => if *yes { "yes" } else { "no" }.to_owned(),
    }
}

pub(crate) fn passes(left: &Value, how: How, right: &Value) -> bool {
    match how {
        How::Is => left == right,
        How::IsNot => left != right,
        How::AtLeast => left >= right,
        How::AtMost => left <= right,
    }
}

impl<'a> Env<'a> {
    pub(crate) fn of(asked: &'a Asked<'a>) -> Self {
        let here = match &asked.because {
            Because::Press(pressed) => pressed.row.clone().map(Here::Row),
            Because::Time | Because::Event(_) | Because::Looking => None,
        };
        Self {
            asked,
            values: BTreeMap::new(),
            traces: BTreeMap::new(),
            here,
        }
    }

    pub(crate) fn inside(&self, here: Here) -> Self {
        Self {
            asked: self.asked,
            values: self.values.clone(),
            traces: self.traces.clone(),
            here: Some(here),
        }
    }

    pub(crate) fn rows(&self, name: &str) -> Vec<Row> {
        match (name, &self.here, self.values.get(name)) {
            ("row.rows", Some(Here::Group(group)), _) => group.rows.clone(),
            (_, _, Some(Held::Rows(rows))) => rows.clone(),
            (_, _, Some(Held::Groups(_) | Held::Number(_) | Held::YesNo(_)) | None) => Vec::new(),
        }
    }

    pub(crate) fn each(&self, name: &str) -> Vec<Here> {
        match self.values.get(name) {
            Some(Held::Groups(groups)) => groups.iter().cloned().map(Here::Group).collect(),
            Some(Held::Rows(_) | Held::Number(_) | Held::YesNo(_)) | None => {
                self.rows(name).into_iter().map(Here::Row).collect()
            }
        }
    }

    fn row_field(&self, field: &str) -> Option<Value> {
        match self.here.as_ref()? {
            Here::Row(row) => row.get(field).cloned(),
            Here::Group(_) if field == "count" => None,
            Here::Group(group) => group
                .rows
                .first()?
                .get(field.strip_prefix("first.").unwrap_or(field))
                .cloned(),
        }
    }

    fn event_row(&self) -> Option<&Row> {
        match &self.asked.because {
            Because::Event(row) => Some(row),
            Because::Time | Because::Press(_) | Because::Looking => None,
        }
    }

    fn typed(&self, field: &str) -> Option<Value> {
        match &self.asked.because {
            Because::Press(pressed) => pressed.typed.get(field).cloned().map(Value::Text),
            Because::Time | Because::Event(_) | Because::Looking => None,
        }
    }

    pub(crate) fn value(&self, point: &Point) -> Result<Value, Stopped> {
        let nothing = || Value::Text(String::new());
        Ok(match point {
            Point::Words(pieces) => Value::Text(self.pieces(pieces)?),
            Point::Number(number) => Value::Number(*number),
            Point::YesNo(yes) => Value::YesNo(*yes),
            Point::Today => Value::Day(self.asked.today),
            Point::DaysFromToday(days) => match self.value(days)? {
                Value::Number(days) => Value::Day(self.asked.today.saturating_add(days)),
                Value::Text(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_) => nothing(),
            },
            Point::Choice(id) => {
                let chosen = self.asked.chosen.get(id).cloned();
                chosen.ok_or_else(|| Stopped::ChooseAgain(id.clone()))?
            }
            Point::Event(field) => self
                .event_row()
                .and_then(|row| row.get(field))
                .cloned()
                .unwrap_or_else(nothing),
            Point::Row(field) => self.row_field(field).unwrap_or_else(nothing),
            Point::Typed(field) => self.typed(field).unwrap_or_else(nothing),
            Point::Value(name) => match self.values.get(name) {
                Some(Held::Number(number)) => Value::Number(*number),
                Some(Held::YesNo(yes)) => Value::YesNo(*yes),
                Some(Held::Rows(_) | Held::Groups(_)) | None => nothing(),
            },
            Point::OpenBook => self.asked.open_book.clone().map_or_else(nothing, Value::Book),
        })
    }

    fn pieces(&self, pieces: &[Piece]) -> Result<String, Stopped> {
        let mut text = String::new();
        for piece in pieces {
            match piece {
                Piece::Said(said) => text.push_str(said),
                Piece::Slot(point) => text.push_str(&words(&self.value(point)?)),
            }
        }
        Ok(text)
    }

    pub(crate) fn text(&self, point: &Point) -> Result<String, Stopped> {
        self.value(point).map(|value| words(&value))
    }

    pub(crate) fn count(&self, point: &Point) -> Result<usize, Stopped> {
        Ok(match self.value(point)? {
            Value::Number(number) => usize::try_from(number).unwrap_or(0),
            Value::Text(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_) => 0,
        })
    }

    pub(crate) fn kept(&self, rows: Vec<Row>, tests: &[Test]) -> Result<Vec<Row>, Stopped> {
        let mut wanted = Vec::new();
        for test in tests {
            wanted.push((test, self.value(&test.value)?));
        }
        let fits = |row: &Row| {
            let mut all = wanted.iter();
            all.all(|(test, value)| row.get(&test.field).is_some_and(|own| passes(own, test.how, value)))
        };
        Ok(rows.into_iter().filter(fits).collect())
    }

    pub(crate) fn filled(&self, filled: &Filled, onto: Row) -> Result<Row, Stopped> {
        let mut row = onto;
        for (name, point) in filled {
            row.values.insert(name.clone(), self.value(point)?);
            row.depends_on(&self.trace(point));
        }
        Ok(row)
    }

    pub(crate) fn trace(&self, point: &Point) -> Vec<Reached> {
        match point {
            Point::Row(_) => match &self.here {
                Some(Here::Row(row)) => row.reached.clone(),
                Some(Here::Group(group)) => group.rows.iter().flat_map(|row| row.reached.clone()).collect(),
                None => Vec::new(),
            },
            Point::Event(_) => self.event_row().map_or_default(|row| row.reached.clone()),
            Point::Value(name) => self.traces.get(name).cloned().unwrap_or_default(),
            Point::DaysFromToday(days) => self.trace(days),
            Point::Words(pieces) => {
                let slots = pieces.iter().filter_map(|piece| match piece {
                    Piece::Slot(point) => Some(self.trace(point)),
                    Piece::Said(_) => None,
                });
                slots.flatten().collect()
            }
            Point::Number(_)
            | Point::YesNo(_)
            | Point::Choice(_)
            | Point::Typed(_)
            | Point::Today
            | Point::OpenBook => Vec::new(),
        }
    }
}
