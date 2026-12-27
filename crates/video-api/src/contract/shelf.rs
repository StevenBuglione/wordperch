use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::ops::Deref;

use wordperch_core::db::Db;

use super::held;
use crate::{
    Access, Ages, Changes, ClipKind, Entry, File, FilePlace, Film, Films, Identifier, Identity, Index, Item, Kind,
    Link, Links, Named, Playable, Relation, Saved, Section, Shown, Subject, Subtitles, Trailer, Trailers, Version,
    Viewer, Wanted, Watching,
};

pub trait Lab<D: Db>: Access<D> + Index<D> + Links<D> + Trailers<D> + Films<D> + Watching<D> {}

impl<D: Db, V: Access<D> + Index<D> + Links<D> + Trailers<D> + Films<D> + Watching<D>> Lab<D> for V {}

fn imdb(value: &str) -> Identifier {
    Identifier {
        kind: "imdb".to_owned(),
        value: value.to_owned(),
    }
}

pub(super) fn film(id: &str, title: &str, year: u16, known_as: &[&str]) -> Entry {
    Entry {
        item: Item {
            id: id.to_owned(),
            revision: "1".to_owned(),
            kind: Kind::Film,
            title: title.to_owned(),
            parent: None,
            number: None,
            clip: None,
            year: Some(year),
            section: None,
            identifiers: known_as.iter().map(|value| imdb(value)).collect(),
            minimum_age: None,
            versions: Vec::new(),
        },
        files: Vec::new(),
        description: None,
        pictures: Vec::new(),
        subtitles: Vec::new(),
    }
}

pub(super) fn clip(id: &str, of: &str) -> Entry {
    let mut entry = film(id, "Trailer", 2020, &[]);
    entry.item.kind = Kind::Clip;
    entry.item.clip = Some(ClipKind::Trailer);
    entry.item.parent = Some(of.to_owned());
    playing(entry)
}

pub(super) fn playing(mut entry: Entry) -> Entry {
    entry.item.versions = vec![Version {
        id: "file".to_owned(),
        file: true,
    }];
    entry.files = vec![File {
        version: "file".to_owned(),
        place: FilePlace {
            folder: "folder".to_owned(),
            path: format!("{}.mp4", entry.item.id),
            stamp: "1:2:3".to_owned(),
        },
    }];
    entry
}

pub(super) fn typed(title: &str, year: Option<u16>, known_as: Option<&str>) -> Wanted {
    Wanted {
        film: Named::Typed(Identity {
            kind: Kind::Film,
            title: title.to_owned(),
            year,
            identifiers: known_as.map(imdb).into_iter().collect(),
        }),
        relation: Relation::Adaptation,
    }
}

pub(super) fn known(id: &str) -> Wanted {
    Wanted {
        film: Named::Known(id.to_owned()),
        relation: Relation::Adaptation,
    }
}

pub(super) struct Bench<'a, 'c, D: Db + 'a, V>
where
    'c: 'a,
{
    pub(super) tx: &'a D::Tx<'c>,
    sources: Vec<String>,
    count: Cell<u32>,
    video: PhantomData<V>,
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

impl<'a, 'c, D: Db, V: Lab<D>> Bench<'a, 'c, D, V>
where
    D::Failure: Debug,
    D::Tx<'c>: Deref<Target = D::Conn>,
{
    pub(super) fn new(tx: &'a D::Tx<'c>) -> Self {
        Self::sharing(tx, &["video-files"])
    }

    pub(super) fn sharing(tx: &'a D::Tx<'c>, sources: &[&str]) -> Self {
        Self {
            tx,
            sources: owned(sources),
            count: Cell::new(0),
            video: PhantomData,
        }
    }

    pub(super) fn viewer<'v>(&'v self, reader: &'v str, ages: Option<Ages>) -> Viewer<'v> {
        Viewer {
            reader,
            ages,
            shared: false,
            sources: &self.sources,
        }
    }

    pub(super) fn begin(&self, source: &str, viewers: &[&str]) -> Result<(), String> {
        held("begin", V::begin(self.tx, source, &owned(viewers), 1))
    }

    pub(super) fn change(&self, source: &str, entries: Vec<Entry>, gone: &[&str]) -> Result<(), String> {
        let mut sections: Vec<Section> = Vec::new();
        for id in entries.iter().filter_map(|entry| entry.item.section.as_ref()) {
            if sections.iter().all(|one| one.id != *id) {
                sections.push(Section {
                    id: id.clone(),
                    name: id.to_uppercase(),
                });
            }
        }
        let changes = Changes {
            sections,
            changed: entries,
            gone: owned(gone),
        };
        held("change", V::change(self.tx, source, &changes, 2))?;
        held("finish", V::finish(self.tx, source, 3))
    }

    pub(super) fn known(&self, source: &str) -> Result<BTreeMap<String, String>, String> {
        held("known", V::known(self.tx, source))
    }

    pub(super) fn keep_only(&self, sources: &[&str]) -> Result<bool, String> {
        held("keep only", V::keep_only(self.tx, &owned(sources)))
    }

    pub(super) fn viewers(&self, source: &str) -> Result<Vec<String>, String> {
        held("viewers", V::viewers(self.tx, source))
    }

    pub(super) fn allow(&self, source: &str, readers: &[&str]) -> Result<(), String> {
        held("allow", V::allow(self.tx, source, &owned(readers), 4))
    }

    pub(super) fn search(&self, words: &str) -> Result<Vec<Film>, String> {
        Ok(held("search", V::search(self.tx, words, 20))?.films)
    }

    pub(super) fn link(&self, subject: &Subject, wanted: &Wanted) -> Result<Saved, String> {
        self.count.set(self.count.get() + 1);
        let id = format!("link-{}", self.count.get());
        held("link", V::add(self.tx, &id, subject, wanted, super::READER, 5))
    }

    pub(super) fn relink(&self, id: &str, wanted: &Wanted) -> Result<Saved, String> {
        held("relink", V::relink(self.tx, id, wanted, super::READER, 6))
    }

    pub(super) fn unlink(&self, id: &str) -> Result<bool, String> {
        held("remove", V::remove(self.tx, id))
    }

    pub(super) fn links(&self, subject: &Subject) -> Result<Vec<Link>, String> {
        held("links", V::of(self.tx, std::slice::from_ref(subject)))
    }

    pub(super) fn films(&self, reader: &str, subject: &Subject) -> Result<Vec<Shown>, String> {
        self.films_for(reader, None, subject)
    }

    pub(super) fn films_for(&self, reader: &str, ages: Option<Ages>, subject: &Subject) -> Result<Vec<Shown>, String> {
        let subjects = std::slice::from_ref(subject);
        held("films", V::films(self.tx, self.viewer(reader, ages), subjects))
    }

    pub(super) fn playable(&self, reader: &str, ages: Option<Ages>, work: &str) -> Result<Option<Playable>, String> {
        held("playable", V::playable(self.tx, self.viewer(reader, ages), work))
    }

    pub(super) fn subtitles(&self, item: &str, version: &str) -> Result<Vec<Subtitles>, String> {
        held("subtitles", V::subtitles(self.tx, "video-files", item, version))
    }

    pub(super) fn trailer(&self, reader: &str, subject: &Subject) -> Result<Option<Trailer>, String> {
        let shown = self.films(reader, subject)?;
        let Some(film) = shown.first() else { return Ok(None) };
        let trailer = held("trailer", V::trailer(self.tx, self.viewer(reader, None), &film.work))?;
        assert_eq!(film.trailer, trailer.is_some());
        Ok(trailer)
    }

    pub(super) fn books(&self, reader: &str) -> Result<Vec<String>, String> {
        let found = held("books", V::books(self.tx, self.viewer(reader, None)))?;
        Ok(found.into_iter().map(|one| one.book).collect())
    }

    pub(super) fn may_go_on(&self, reader: &str, ages: Option<Ages>, trailer: &Trailer) -> Result<bool, String> {
        held("may go on", V::may_go_on(self.tx, self.viewer(reader, ages), trailer))
    }
}
