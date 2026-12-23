use std::collections::{BTreeMap, BTreeSet};

use wordperch_backup_storage_api::{Problem, Sent, Set, Storage, Stored};
use wordperch_crypto::copies::{HEADER, PIECE};
use wordperch_jobs_api::backup::{Origin, Saved, surplus};

use super::layout::{self, Held, Shape};
use super::patient::{Pace, Patient};
use super::record::{self, Record};

const LEFT_ALONE: i64 = 2 * 86_400;

struct Shelf<'a> {
    set: &'a Set,
    held: Held,
    records: BTreeMap<String, Record>,
    unreadable: bool,
}

impl<'a> Shelf<'a> {
    async fn read(storage: &Patient<'_>, set: &'a Set) -> Result<Self, Problem> {
        let held = Held::new(storage.all(&layout::folder(&set.id)).await?);
        let (mut records, mut unreadable) = (BTreeMap::new(), false);
        for copy in held.records(&set.id) {
            match record::read(storage, set, &copy, &held).await {
                Ok(record) => drop(records.insert(copy, record)),
                Err(Problem::Changed | Problem::NewerCopy) => unreadable = true,
                Err(problem) => return Err(problem),
            }
        }
        Ok(Self {
            set,
            held,
            records,
            unreadable,
        })
    }

    async fn ours(&self, storage: &Patient<'_>, file: &Stored) -> Result<bool, Problem> {
        let start = u64::try_from(HEADER + PIECE + 16).unwrap_or(u64::MAX);
        let read = storage.read(&file.name, 0, file.size.min(start)).await?;
        Ok(self.set.key.made(&file.name, &read, file.size))
    }

    async fn delete(&mut self, storage: &Patient<'_>, name: &str) -> Result<(), Problem> {
        let Some(file) = self.held.get(name).cloned() else {
            return Ok(());
        };
        if self.ours(storage, &file).await? {
            storage.delete(name).await?;
            self.held.remove(name);
        }
        Ok(())
    }

    async fn delete_copy(&mut self, storage: &Patient<'_>, copy: &str) -> Result<(), Problem> {
        self.delete(storage, &layout::record(&self.set.id, copy)).await?;
        self.records.remove(copy);
        self.delete(storage, &layout::database(&self.set.id, copy)).await
    }

    fn left_over(&self, old: impl Fn(&Stored) -> bool) -> Result<Vec<String>, Problem> {
        let mut needed = BTreeSet::new();
        for record in self.records.values() {
            needed.append(&mut record.books(self.set)?);
        }
        let id = &self.set.id;
        Ok(self
            .held
            .files()
            .filter(|file| match layout::shape(id, &file.name) {
                Some(Shape::Book) => !self.unreadable && !needed.contains(&file.name),
                Some(Shape::Database(copy)) => self.held.get(&layout::record(id, copy)).is_none(),
                Some(Shape::Record(_)) | None => false,
            })
            .filter(|file| old(file))
            .map(|file| file.name.clone())
            .collect())
    }

    fn empty(&self) -> bool {
        self.held
            .files()
            .all(|file| layout::shape(&self.set.id, &file.name).is_none())
    }
}

struct Candidate {
    shelf: usize,
    copy: String,
    number: i64,
    made_at: i64,
}

fn no_longer_kept(shelves: &[Shelf<'_>], sent: &Sent, old: impl Fn(&Stored) -> bool) -> Vec<(usize, String)> {
    let (mut good, mut going) = (Vec::new(), Vec::new());
    for (at, shelf) in shelves.iter().enumerate() {
        for (copy, record) in &shelf.records {
            if record.complete(shelf.set, copy, &shelf.held) {
                good.push(Candidate {
                    shelf: at,
                    copy: copy.clone(),
                    number: record.number,
                    made_at: record.made_at,
                });
            } else if shelf.held.get(&layout::record(&shelf.set.id, copy)).is_some_and(&old) {
                going.push((at, copy.clone()));
            }
        }
    }
    good.sort_by_key(|found| std::cmp::Reverse((found.copy == sent.last.copy, found.number, found.made_at)));
    let listed: Vec<Saved> = good
        .iter()
        .map(|found| Saved {
            name: found.copy.clone(),
            origin: Origin::Nightly,
            at: found.made_at,
            bytes: 0,
        })
        .collect();
    let surplus = surplus(&listed);
    going.extend(
        good.into_iter()
            .filter(|found| surplus.contains(&found.copy))
            .map(|found| (found.shelf, found.copy)),
    );
    going.retain(|(_, copy)| *copy != sent.last.copy);
    going
}

pub async fn tidy(
    storage: &dyn Storage,
    set: &Set,
    former: &[Set],
    done: &Sent,
    pace: Pace,
) -> Result<Vec<String>, Problem> {
    let storage = &Patient::new(storage, pace);
    let current = Shelf::read(storage, set).await?;
    let good = current
        .records
        .get(&done.last.copy)
        .is_some_and(|record| record.complete(set, &done.last.copy, &current.held));
    let newest = current
        .held
        .get(&layout::record(&set.id, &done.last.copy))
        .and_then(|file| file.changed);
    let Some(newest) = newest.filter(|_| good) else {
        return Err(Problem::Changed);
    };
    let old = |file: &Stored| file.changed.is_some_and(|at| newest.saturating_sub(at) > LEFT_ALONE);
    let mut shelves = vec![current];
    for set in former {
        shelves.push(Shelf::read(storage, set).await?);
    }
    for (at, copy) in no_longer_kept(&shelves, done, old) {
        if let Some(shelf) = shelves.get_mut(at) {
            shelf.delete_copy(storage, &copy).await?;
        }
    }
    for shelf in &mut shelves {
        for name in shelf.left_over(old)? {
            shelf.delete(storage, &name).await?;
        }
    }
    Ok(shelves
        .iter()
        .skip(1)
        .filter(|shelf| shelf.empty())
        .map(|shelf| shelf.set.id.clone())
        .collect())
}
