use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz023456789";
const SHORTEST: usize = 4;
const LONGEST: usize = 11;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeenPage {
    pub id: String,
    pub revision: Option<i64>,
    lines: HashMap<String, String>,
}

#[derive(Debug, Default)]
pub struct PageDesk {
    pages: HashMap<String, SeenPage>,
    books: Vec<String>,
    rules: HashMap<String, String>,
    helpers: HashMap<String, String>,
    proposed: Vec<String>,
}

fn key<T>(held: &mut HashMap<String, T>, first: char, id: &str, same: impl Fn(&T) -> bool) -> String {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    let mut left = hasher.finish();
    let mut name = String::from(first);
    while name.len() <= LONGEST {
        let at = usize::try_from(left % 32).unwrap_or(0);
        name.push(LETTERS.get(at).copied().map_or('a', char::from));
        left /= 32;
        if name.len() > SHORTEST && held.get(&name).is_none_or(&same) {
            break;
        }
    }
    name
}

impl PageDesk {
    pub fn page(&mut self, id: &str) -> String {
        let name = key(&mut self.pages, 'p', id, |seen| seen.id == id);
        self.pages.entry(name.clone()).or_insert_with(|| SeenPage {
            id: id.to_owned(),
            ..SeenPage::default()
        });
        name
    }

    pub fn line(&mut self, page: &str, id: &str) -> String {
        let page = self.page(page);
        let Some(seen) = self.pages.get_mut(&page) else {
            return String::new();
        };
        let name = key(&mut seen.lines, 'b', id, |held| held == id);
        seen.lines.insert(name.clone(), id.to_owned());
        name
    }

    pub fn rule(&mut self, id: &str) -> String {
        let name = key(&mut self.rules, 'r', id, |held| held == id);
        self.rules.insert(name.clone(), id.to_owned());
        name
    }

    pub fn known_rule(&self, key: &str) -> Option<&str> {
        self.rules.get(key.trim()).map(String::as_str)
    }

    pub fn helper(&mut self, id: &str) -> String {
        let name = key(&mut self.helpers, 'h', id, |held| held == id);
        self.helpers.insert(name.clone(), id.to_owned());
        name
    }

    pub fn known_helper(&self, key: &str) -> Option<&str> {
        self.helpers.get(key.trim()).map(String::as_str)
    }

    pub fn proposes(&mut self, helper: &str, most: usize) -> bool {
        if self.proposed.iter().any(|known| known == helper) {
            return true;
        }
        let fits = self.proposed.len() < most;
        if fits {
            self.proposed.push(helper.to_owned());
        }
        fits
    }

    pub fn read(&mut self, page: &str, revision: i64) {
        let page = self.page(page);
        if let Some(seen) = self.pages.get_mut(&page) {
            seen.revision = Some(revision);
        }
    }

    pub fn used(&mut self, book: &str) {
        if !self.books.iter().any(|known| known == book) {
            self.books.push(book.to_owned());
        }
    }

    pub fn books(&self) -> Vec<String> {
        self.books.clone()
    }

    pub fn find(&self, key: &str) -> Option<&SeenPage> {
        self.pages.get(key.trim())
    }

    pub fn known(&self, id: &str) -> Option<&SeenPage> {
        self.pages.values().find(|seen| seen.id == id)
    }
}

impl SeenPage {
    pub fn line(&self, key: &str) -> Option<&str> {
        self.lines.get(key.trim()).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_and_its_lines_keep_their_keys_from_one_answer_to_the_next() {
        let (mut first, mut later) = (PageDesk::default(), PageDesk::default());
        let _another = later.page("another");
        let page = first.page("page-1");
        assert_eq!(page, later.page("page-1"));
        assert_eq!(first.line("page-1", "block-1"), later.line("page-1", "block-1"));
        assert!(page.starts_with('p') && page.len() == SHORTEST + 1);
    }

    #[test]
    fn a_key_works_only_where_it_was_given() {
        let mut desk = PageDesk::default();
        let line = desk.line("page-1", "block-1");
        let (one, two) = (desk.page("page-1"), desk.page("page-2"));
        assert_eq!(desk.find(&one).and_then(|page| page.line(&line)), Some("block-1"));
        assert_eq!(desk.find(&two).and_then(|page| page.line(&line)), None);
        assert_eq!(PageDesk::default().find(&one), None);
        let rule = desk.rule("rule-1");
        assert_eq!(desk.known_rule(&rule), Some("rule-1"));
        assert_eq!(PageDesk::default().known_rule(&rule), None);
    }

    #[test]
    fn an_answer_proposes_for_few_helpers_and_may_correct_itself() {
        let mut desk = PageDesk::default();
        let sunday = desk.helper("helper-1");
        assert_eq!(desk.known_helper(&sunday), Some("helper-1"));
        assert_eq!(PageDesk::default().known_helper(&sunday), None);
        let asked = ["helper-1", "helper-2", "helper-1", "helper-3"].map(|id| desk.proposes(id, 2));
        assert_eq!(asked, [true, true, true, false]);
    }

    #[test]
    fn many_lines_never_share_a_key() {
        let mut desk = PageDesk::default();
        let keys: Vec<String> = (0..500).map(|n| desk.line("page-1", &format!("block-{n}"))).collect();
        let page = desk.page("page-1");
        for (n, key) in keys.iter().enumerate() {
            let id = desk.find(&page).and_then(|page| page.line(key));
            assert_eq!(id, Some(format!("block-{n}").as_str()));
        }
    }
}
