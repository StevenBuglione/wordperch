use std::collections::BTreeMap;

use wordperch_creations_api::format::{ChoiceKind, Creation, Fields, How, Kind, Piece, Point, Test};

use crate::json::Notes;

#[derive(Debug, Clone)]
pub(crate) enum Shape {
    Rows {
        fields: Fields,
        origin: Option<String>,
    },
    Groups {
        by: Fields,
        fields: Fields,
        origin: Option<String>,
    },
    Number,
    YesNo,
}

impl Shape {
    pub(crate) fn origin(&self) -> Option<&str> {
        match self {
            Self::Rows { origin, .. } | Self::Groups { origin, .. } => origin.as_deref(),
            Self::Number | Self::YesNo => None,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Scope<'a> {
    pub(crate) creation: &'a Creation,
    pub(crate) notes: &'a Notes,
    pub(crate) values: BTreeMap<String, Shape>,
    pub(crate) event: Option<Fields>,
    pub(crate) typed: Vec<String>,
    pub(crate) row: Option<Shape>,
    pub(crate) open_book: bool,
}

fn find(fields: &Fields, name: &str) -> Option<Kind> {
    fields.iter().find(|(field, _)| field == name).map(|(_, kind)| *kind)
}

impl Scope<'_> {
    pub(crate) fn rows(&self, name: &str, at: &str) -> Option<Shape> {
        if name == "row.rows" {
            return self.group_rows(at);
        }
        let found = self
            .values
            .get(name)
            .filter(|shape| shape.origin().is_some() || !matches!(shape, Shape::Number | Shape::YesNo));
        if found.is_none() {
            self.notes
                .add(at, format!("\"{name}\" isn't a set of things from an earlier step."));
        }
        found.cloned()
    }

    fn group_rows(&self, at: &str) -> Option<Shape> {
        if let Some(Shape::Groups { fields, origin, .. }) = &self.row {
            return Some(Shape::Rows {
                fields: fields.clone(),
                origin: origin.clone(),
            });
        }
        self.notes.add(at, "\"row.rows\" works only inside a group.");
        None
    }

    pub(crate) fn inside(&self, row: Option<Shape>) -> Self {
        let mut inner = self.clone();
        if row.is_some() {
            inner.row = row;
        }
        inner
    }

    fn row_field(&self, field: &str) -> Option<Kind> {
        match self.row.as_ref()? {
            Shape::Rows { fields, .. } => find(fields, field),
            Shape::Groups { by, fields, .. } => match field.strip_prefix("first.") {
                Some(inner) => find(fields, inner),
                None if field == "count" => Some(Kind::Number),
                None => find(by, field),
            },
            Shape::Number | Shape::YesNo => None,
        }
    }

    fn chosen(&self, id: &str, at: &str) -> Option<Kind> {
        let Some(choice) = self.creation.choice(id) else {
            self.notes.add(at, format!("There is no choice called \"{id}\"."));
            return None;
        };
        match choice.kind {
            ChoiceKind::Book => Some(Kind::Book),
            ChoiceKind::Minutes | ChoiceKind::Number | ChoiceKind::Lines => Some(Kind::Number),
            ChoiceKind::Weekday => Some(Kind::Text),
            ChoiceKind::Shelf | ChoiceKind::Collection | ChoiceKind::OwnCollection | ChoiceKind::Connection => {
                self.notes
                    .add(at, format!("\"{}\" can't be used as a value.", choice.label));
                None
            }
        }
    }

    fn or_say(&self, found: Option<Kind>, at: &str, what: &str, name: &str) -> Option<Kind> {
        if found.is_none() {
            self.notes.add(at, format!("{what} has no \"{name}\" here."));
        }
        found
    }

    pub(crate) fn kind(&self, point: &Point, at: &str) -> Option<Kind> {
        match point {
            Point::Words(pieces) => {
                self.pieces(pieces, at);
                Some(Kind::Text)
            }
            Point::Number(_) => Some(Kind::Number),
            Point::YesNo(_) => Some(Kind::YesNo),
            Point::Today => Some(Kind::Date),
            Point::Choice(id) => self.chosen(id, at),
            Point::Event(field) => {
                let found = self.event.as_ref().and_then(|fields| find(fields, field));
                self.or_say(found, at, "What happened", field)
            }
            Point::Row(field) => self.or_say(self.row_field(field), at, "This thing", field),
            Point::Typed(field) => {
                let found = self.typed.contains(field).then_some(Kind::Text);
                self.or_say(found, at, "What was typed", field)
            }
            Point::Value(name) => {
                let found = match self.values.get(name) {
                    Some(Shape::Number) => Some(Kind::Number),
                    Some(Shape::YesNo) => Some(Kind::YesNo),
                    Some(Shape::Rows { .. } | Shape::Groups { .. }) | None => None,
                };
                self.or_say(found, at, "What was worked out", name)
            }
            Point::DaysFromToday(days) => {
                self.expect(days, Kind::Number, at);
                Some(Kind::Date)
            }
            Point::OpenBook => {
                if !self.open_book {
                    self.notes.add(at, "No book is open here.");
                }
                Some(Kind::Book)
            }
        }
    }

    fn pieces(&self, pieces: &[Piece], at: &str) {
        for piece in pieces {
            if let Piece::Slot(point) = piece {
                self.text(point, at);
            }
        }
    }

    pub(crate) fn expect(&self, point: &Point, wanted: Kind, at: &str) {
        if let Some(given) = self.kind(point, at)
            && !wanted.takes(given)
        {
            let says = format!("This has to be {}, not {}.", wanted.words(), given.words());
            self.notes.add(at, says);
        }
    }

    pub(crate) fn text(&self, point: &Point, at: &str) {
        if self.kind(point, at) == Some(Kind::Book) {
            self.notes.add(at, "Use the book's title where words are shown.");
        }
    }

    pub(crate) fn tests(&self, fields: &Fields, tests: &[Test], at: &str) {
        for test in tests {
            let Some(kind) = find(fields, &test.field) else {
                let known: Vec<&str> = fields.iter().map(|(name, _)| name.as_str()).collect();
                let says = format!(
                    "There is no \"{}\" to compare. There is: {}.",
                    test.field,
                    known.join(", ")
                );
                self.notes.add(at, says);
                continue;
            };
            let ordered = matches!(kind, Kind::Number | Kind::Date | Kind::Chapter);
            if matches!(test.how, How::AtLeast | How::AtMost) && !ordered {
                self.notes.add(at, format!("\"{}\" has no more or less.", test.field));
            }
            self.expect(&test.value, kind, at);
        }
    }

    pub(crate) fn field(&self, fields: &Fields, name: &str, at: &str) -> Option<Kind> {
        let found = find(fields, name);
        if found.is_none() {
            self.notes.add(at, format!("There is no \"{name}\" here."));
        }
        found
    }
}
