use std::collections::{BTreeMap, HashMap};

use crate::library::data::ReadingList;

#[derive(Debug, Default)]
pub(super) struct Lists {
    pub(super) owned: BTreeMap<i32, ReadingList>,
    pub(super) items: HashMap<(i32, i32), i32>,
    pub(super) next: i32,
}

impl Lists {
    pub(super) fn item(&mut self, list: i32, book: i32) -> i32 {
        if let Some(id) = self.items.get(&(list, book)) {
            return *id;
        }
        self.next += 1;
        self.items.insert((list, book), self.next);
        self.next
    }
}
