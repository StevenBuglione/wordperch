use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use wordperch_contract::types::{NotePageChange, NotePageChangeOrigin};
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{Notebook as _, Outcome, Step};
use wordperch_store::Error;

use crate::bench::{Bench, edit, page, words};

const PAGES: [&str; 3] = ["a", "b", "c"];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % sides
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        let at = self.roll(from.len());
        &from[at]
    }
}

type State = BTreeMap<String, String>;
type Was = BTreeMap<String, (Option<String>, String)>;

fn state(bench: &Bench) -> State {
    let mut state = State::new();
    let mut add = |sql: &str| {
        let mut statement = bench.db.prepare(sql).unwrap();
        let mut rows = statement.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            state.insert(r.get(0).unwrap(), r.get(1).unwrap());
        }
    };
    add("SELECT id||'/title', title||title_by||coalesce(title_places,'') FROM notebook_page");
    add("SELECT id||'/layout', layout||layout_by FROM notebook_page");
    add("SELECT id||'/live', 'live' FROM notebook_page WHERE deleted_at IS NULL");
    add("SELECT page_id||'/'||id||'/order', sort FROM notebook_block");
    add(
        "SELECT page_id||'/'||id||'/content', json_array(kind, text, depth, fields, spans, sources, author, places)
         FROM notebook_block",
    );
    state
}

fn operation(dice: &mut Dice, blocks: &[String], turn: usize) -> Value {
    let pool: Vec<String> = (0..12).map(|n| format!("b{n}")).collect();
    let free: Vec<&String> = pool.iter().filter(|id| !blocks.contains(id)).collect();
    let choice = dice.roll(10);
    if blocks.is_empty() || (choice < 3 && !free.is_empty()) {
        let id = *dice.pick(&free);
        let mut insert = json!({"type": "insert", "block": words(id, &format!("new {turn}"))});
        if !blocks.is_empty() && dice.roll(4) > 0 {
            let side = *dice.pick(&["after", "before"]);
            insert[side] = json!(dice.pick(blocks));
        }
        return insert;
    }
    let block = dice.pick(blocks).clone();
    match choice {
        3..=5 => json!({"type": "change", "block": block, "text": format!("words {turn}"), "depth": dice.roll(3)}),
        6 => json!({"type": "remove", "block": block}),
        7 => json!({"type": "title", "title": format!("Title {turn}")}),
        8 if turn.is_multiple_of(2) => json!({"type": "layout", "layout": *dice.pick(&["plain", "wide", "cards"])}),
        _ => match blocks.iter().find(|other| **other != block) {
            Some(other) => json!({"type": "move", "block": block, *dice.pick(&["after", "before"]): other}),
            None => json!({"type": "change", "block": block, "kind": "heading"}),
        },
    }
}

fn step(bench: &Bench, dice: &mut Dice, name: &str, turn: usize) -> Step {
    let id = format!("my-page-{name}");
    let Ok(held) = Notebook::page(&bench.db, "ann", &id) else {
        let blocks: Vec<Value> = (0..dice.roll(5)).map(|n| words(&format!("b{n}"), "first")).collect();
        let mut new = page(name, None, &blocks);
        new.id = Some(id);
        return Step::Make(new);
    };
    if dice.roll(12) == 0 {
        return Step::Delete(id);
    }
    let mut blocks: Vec<String> = held.blocks.into_iter().map(|block| block.id).collect();
    let mut operations = Vec::new();
    for _ in 0..=dice.roll(4) {
        let next = operation(dice, &blocks, turn);
        match next["type"].as_str().unwrap() {
            "insert" => blocks.push(next["block"]["id"].as_str().unwrap().to_owned()),
            "remove" => blocks.retain(|id| next["block"] != json!(id)),
            _ => {}
        }
        operations.push(next);
    }
    edit(&id, held.page.revision, &operations, &[])
}

fn turn(bench: &Bench, dice: &mut Dice, at: usize) -> Option<NotePageChange> {
    let origin = *dice.pick(&[
        NotePageChangeOrigin::Reader,
        NotePageChangeOrigin::Talk,
        NotePageChangeOrigin::Chat,
        NotePageChangeOrigin::Tidy,
    ]);
    let first = dice.roll(PAGES.len());
    let count = 1 + dice.roll(2);
    let mut steps = Vec::new();
    for name in PAGES.iter().cycle().skip(first).take(count) {
        let gone: bool = bench
            .db
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM notebook_page WHERE id='my-page-'||? AND deleted_at IS NOT NULL)",
                [name],
                |r| r.get(0),
            )
            .unwrap();
        if !gone {
            steps.push(step(bench, dice, name, at));
        }
    }
    if steps.is_empty() {
        return None;
    }
    match bench.by(origin, steps) {
        Ok(Outcome::Applied(applied)) => Some(applied.change),
        Err(Error::Failure("notebook_written_by_reader")) if origin == NotePageChangeOrigin::Tidy => None,
        other => panic!("{other:?}"),
    }
}

#[derive(Default)]
struct Told {
    owner: BTreeMap<String, String>,
    before: BTreeMap<String, Was>,
    made: BTreeMap<String, BTreeSet<String>>,
}

impl Told {
    fn applied(&mut self, change: &str, was: &State, now: &State) {
        let keys: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
        for key in keys.into_iter().filter(|key| was.get(*key) != now.get(*key)) {
            let owner = self.owner.insert(key.clone(), change.to_owned()).unwrap_or_default();
            let old = (was.get(key).cloned(), owner);
            self.before
                .entry(change.to_owned())
                .or_default()
                .insert(key.clone(), old);
            let new_page = key.ends_with("/live") && !was.contains_key(&key.replace("/live", "/title"));
            if new_page {
                self.made.entry(change.to_owned()).or_default().insert(key.clone());
            }
        }
    }

    fn mine(&self, key: &str, change: &str) -> bool {
        self.owner.get(key).is_some_and(|owner| owner == change)
    }

    fn block_mine(&self, key: &str, change: &str) -> bool {
        let block = key.rsplit_once('/').map_or(key, |(block, _)| block);
        ["order", "content"]
            .iter()
            .all(|part| self.mine(&format!("{block}/{part}"), change))
    }

    fn undone(&mut self, change: &str, was: &State) -> State {
        let mut now = was.clone();
        let before = self.before.get(change).cloned().unwrap_or_default();
        let pages: BTreeSet<String> = before
            .keys()
            .filter_map(|key| key.split_once('/').map(|(page, _)| page.to_owned()))
            .collect();
        for page in pages {
            self.undone_on(&page, change, &before, was, &mut now);
        }
        now
    }

    fn undone_on(&mut self, page: &str, change: &str, before: &Was, was: &State, now: &mut State) {
        let (live, prefix) = (format!("{page}/live"), format!("{page}/"));
        if !was.contains_key(&live) {
            let old = before.get(&live).filter(|_| self.mine(&live, change)).cloned();
            if let Some((Some(old), owner)) = old {
                now.insert(live.clone(), old);
                self.owner.insert(live, owner);
            }
            return;
        }
        let made = self.made.get(change).is_some_and(|made| made.contains(&live));
        if made
            && was
                .keys()
                .filter(|key| key.starts_with(&prefix))
                .all(|key| self.mine(key, change))
        {
            now.remove(&live);
            return;
        }
        let ours: Vec<_> = before
            .iter()
            .filter(|(key, (old, _))| {
                let whole = old.is_none() || !was.contains_key(*key);
                key.starts_with(&prefix)
                    && match (key.matches('/').count() == 1, whole) {
                        (true, _) => !made && **key != live && self.mine(key, change),
                        (false, true) => self.block_mine(key, change),
                        (false, false) => self.mine(key, change),
                    }
            })
            .collect();
        for (key, (old, owner)) in ours {
            match old {
                Some(old) => now.insert(key.clone(), old.clone()),
                None => now.remove(key),
            };
            self.owner.insert(key.clone(), owner.clone());
        }
    }
}

fn orders(state: &State) -> BTreeMap<&str, Vec<(&str, &str)>> {
    let mut pages: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for (key, sort) in state.iter().filter(|(key, _)| key.ends_with("/order")) {
        pages
            .entry(key.split('/').next().unwrap())
            .or_default()
            .push((key, sort));
    }
    pages
}

fn agree(now: &State, expected: &State, seed: &str) {
    let rest = |state: &State| -> State {
        let kept = state.iter().filter(|(key, _)| !key.ends_with("/order"));
        kept.map(|(key, value)| (key.clone(), value.clone())).collect()
    };
    assert_eq!(rest(now), rest(expected), "{seed}");
    let blocks = orders(expected);
    for (key, sort) in blocks.values().flat_map(|blocks| blocks.iter()) {
        let page = key.split('/').next().unwrap();
        for (other, _) in blocks[page].iter().filter(|(_, later)| sort < later) {
            assert!(now[*key] < now[*other], "{seed}: {key} is no longer before {other}");
        }
    }
    assert_eq!(
        orders(now).keys().collect::<Vec<_>>(),
        blocks.keys().collect::<Vec<_>>(),
        "{seed}"
    );
}

#[test]
fn undoing_everything_in_turn_walks_back_through_every_state() {
    for seed in 0..80 {
        let bench = Bench::new();
        let mut dice = Dice(seed * 7_919 + 1);
        let mut past = Vec::new();
        for at in 0..40 {
            let before = state(&bench);
            if let Some(change) = turn(&bench, &mut dice, at) {
                past.push((change, before));
            }
        }
        while let Some((change, before)) = past.pop() {
            let undone = bench.undo(&change);
            assert!(undone.kept.is_empty(), "seed {seed}: {:?}", undone.kept);
            let live = |state: &State| -> State {
                let kept = |key: &String| state.contains_key(&format!("{}/live", key.split('/').next().unwrap()));
                state
                    .iter()
                    .filter(|(key, _)| kept(key))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            };
            let (now, before) = (live(&state(&bench)), live(&before));
            let other: Vec<_> = now
                .iter()
                .filter(|(key, value)| before.get(*key) != Some(*value))
                .collect();
            assert!(now == before, "seed {seed}: {other:?}");
        }
    }
}

#[test]
fn undoing_any_change_restores_only_what_it_did_and_leaves_later_edits() {
    for seed in 0..120 {
        let bench = Bench::new();
        let mut dice = Dice(seed * 104_729 + 3);
        let mut told = Told::default();
        let mut open: Vec<NotePageChange> = Vec::new();
        for at in 0..60 {
            let was = state(&bench);
            if !open.is_empty() && dice.roll(3) == 0 {
                let change = open.remove(dice.roll(open.len()));
                bench.undo(&change);
                let expected = told.undone(&change.id, &was);
                agree(&state(&bench), &expected, &format!("seed {seed} turn {at}"));
            } else if let Some(change) = turn(&bench, &mut dice, at) {
                told.applied(&change.id, &was, &state(&bench));
                open.push(change);
            }
            search_and_links_agree(&bench);
        }
    }
}

fn search_and_links_agree(bench: &Bench) {
    bench
        .db
        .execute_batch(
            "INSERT INTO notebook_block_search(notebook_block_search, rank) VALUES('integrity-check', 1);
             INSERT INTO notebook_page_search(notebook_page_search, rank) VALUES('integrity-check', 1);",
        )
        .unwrap();
}
