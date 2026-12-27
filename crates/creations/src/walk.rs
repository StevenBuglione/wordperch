use wordperch_creations_api::format::{Creation, Deed, Does, Draws, Look, Part, Piece, Point, Source, Test, Work};

#[derive(Debug, Default)]
pub(crate) struct Used<'a> {
    pub(crate) sources: Vec<&'a Source>,
    pub(crate) fields: Vec<&'a str>,
}

impl<'a> Used<'a> {
    fn point(&mut self, point: &'a Point) {
        match point {
            Point::Row(field) => self.fields.push(field.strip_prefix("first.").unwrap_or(field)),
            Point::DaysFromToday(days) => self.point(days),
            Point::Words(pieces) => {
                let slots = pieces.iter().filter_map(|piece| match piece {
                    Piece::Slot(point) => Some(point),
                    Piece::Said(_) => None,
                });
                self.points(slots);
            }
            Point::Number(_)
            | Point::YesNo(_)
            | Point::Choice(_)
            | Point::Event(_)
            | Point::Typed(_)
            | Point::Value(_)
            | Point::Today
            | Point::OpenBook => {}
        }
    }

    fn points(&mut self, points: impl IntoIterator<Item = &'a Point>) {
        for point in points {
            self.point(point);
        }
    }

    fn tests(&mut self, tests: &'a [Test]) {
        for test in tests {
            self.fields.push(&test.field);
            self.point(&test.value);
        }
    }

    fn steps(&mut self, looks: &'a [Look], works: &'a [Work]) {
        for look in looks {
            self.sources.push(&look.from);
            self.tests(&look.tests);
            self.fields.extend(look.sort.iter().map(|sort| sort.by.as_str()));
        }
        for work in works {
            match &work.does {
                Does::Keep { tests, .. } => self.tests(tests),
                Does::Matching { field, .. } => self.fields.push(field),
                Does::Group { by, .. } => self.fields.extend(by.iter().map(String::as_str)),
                Does::Compare { left, right, .. } => self.points([left, right]),
                Does::Step { from, .. } => self.point(from),
                Does::First { .. } | Does::Pick { .. } | Does::Count(_) | Does::Ask(_) => {}
            }
        }
    }

    fn deed(&mut self, deed: &'a Deed) {
        match deed {
            Deed::Put { row, .. } | Deed::Set { row, .. } => self.points(row.iter().map(|(_, value)| value)),
            Deed::Message { text } | Deed::Send { text, .. } => self.point(text),
            Deed::Join { keep, .. } => self.point(keep),
            Deed::Shelve { book, .. } | Deed::Write { book, .. } => self.point(book),
        }
    }

    fn parts(&mut self, parts: &'a [Part]) {
        for part in parts {
            match &part.draws {
                Draws::Book { book, note, .. } => self.points([book].into_iter().chain(note)),
                Draws::Person {
                    name,
                    line,
                    aside,
                    words,
                } => self.points([name, line].into_iter().chain(aside).chain(words)),
                Draws::Quote(text) => self.point(text),
                Draws::Row { label, value } => self.points([label, value]),
                Draws::Card { front, back, quote, .. } => self.points([front, back].into_iter().chain(quote)),
                Draws::Path { name, line, .. } => self.fields.extend([name.as_str(), line.as_str()]),
                Draws::Section { title, parts } => {
                    self.point(title);
                    self.parts(parts);
                }
                Draws::Covers { .. } | Draws::Button(_) | Draws::Form(_) => {}
            }
        }
    }

    pub(crate) fn by(creation: &'a Creation) -> Self {
        let mut used = Self::default();
        for rule in &creation.rules {
            used.steps(&rule.look, &rule.work);
            for then in &rule.then {
                used.deed(&then.does);
            }
        }
        for show in &creation.shows {
            used.steps(&show.look, &show.work);
            used.parts(&show.parts);
        }
        used
    }
}
