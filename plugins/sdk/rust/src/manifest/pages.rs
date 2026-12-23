use serde::{Deserialize, Serialize};

use super::supply::{address, label, plain};

const NAMED: [&str; 7] = ["enter", "space", "tab", "up", "down", "left", "right"];
const MOST_PAGES: usize = 8;
const MOST_WORDS: usize = 16;
const MOST_MOVES: usize = 8;
const LONGEST_WORDS: usize = 400;
const LONGEST_MARK: usize = 3;
const MOST_POINTS: usize = 8;
const MOST_LINKS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub name: String,
    pub shows: Vec<String>,
    pub press: String,
    #[serde(default, rename = "box", skip_serializing_if = "Option::is_none")]
    pub checkbox: Option<Checkbox>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkbox {
    pub text: String,
    pub ticked: String,
    pub hint: String,
    pub toggle: String,
    pub focus: String,
    pub moves: Vec<String>,
    pub button: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VendorQuestion {
    pub points: Vec<String>,
    pub links: Vec<VendorLink>,
    pub choice: VendorChoice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VendorLink {
    pub label: String,
    pub address: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VendorChoice {
    pub label: String,
    pub about: String,
    pub reach: String,
}

fn words(text: &str) -> bool {
    text.chars().count() <= LONGEST_WORDS
        && !text.is_empty()
        && text.split_whitespace().collect::<Vec<_>>().join(" ") == *text
}

fn known(key: &str) -> bool {
    NAMED.contains(&key)
}

impl Checkbox {
    fn whole(&self) -> bool {
        let marks = [&self.ticked, &self.focus];
        let texts = [&self.text, &self.hint, &self.button];
        marks
            .into_iter()
            .all(|mark| words(mark) && mark.chars().count() <= LONGEST_MARK)
            && texts.into_iter().chain(&self.others).all(|text| words(text))
            && self.others.len() <= MOST_MOVES
            && (1..=MOST_MOVES).contains(&self.moves.len())
            && self.moves.iter().chain([&self.toggle]).all(|key| known(key))
    }
}

impl Page {
    fn whole(&self) -> bool {
        (1..=20).contains(&self.name.len())
            && self.name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
            && (1..=MOST_WORDS).contains(&self.shows.len())
            && self.shows.iter().all(|text| words(text))
            && known(&self.press)
            && self.checkbox.as_ref().is_none_or(Checkbox::whole)
    }
}

pub(super) fn problems(pages: &[Page]) -> Vec<String> {
    let mut out = Vec::new();
    let once = |page: &Page| pages.iter().filter(|other| other.name == page.name).count() == 1;
    if pages.len() > MOST_PAGES || !pages.iter().all(|page| page.whole() && once(page)) {
        out.push(format!(
            "harness.terminal.pages may hold {MOST_PAGES} pages, each with its own name, the exact words it shows and \
             keys from {}",
            NAMED.join(", ")
        ));
    }
    if pages.iter().filter(|page| page.checkbox.is_some()).count() > 1 {
        out.push("harness.terminal.pages may have one box: a reader answers one question".into());
    }
    out
}

impl VendorQuestion {
    pub(super) fn problems(&self) -> Vec<String> {
        let choice = &self.choice;
        let sentences = self.points.iter().chain([&choice.about, &choice.reach]);
        let said =
            !self.points.is_empty() && self.points.len() <= MOST_POINTS && sentences.into_iter().all(|t| plain(t));
        let linked = (1..=MOST_LINKS).contains(&self.links.len())
            && self
                .links
                .iter()
                .all(|link| label(&link.label) && address(&link.address));
        if said && linked && label(&choice.label) {
            return Vec::new();
        }
        vec![format!(
            "harness.supply.question needs 1 to {MOST_POINTS} plain points, 1 to {MOST_LINKS} https links to the \
             vendor's own pages, and a choice with a label, what it does and where it applies"
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn page() -> Page {
        let made = serde_json::from_value(json!({
            "name": "terms", "shows": ["Terms", "I agree to share"], "press": "enter",
            "box": {"text": "I agree to share", "ticked": "[x]", "hint": "enter Toggle", "toggle": "enter",
                "focus": ">", "moves": ["down"], "button": "[Done]", "others": ["[Back]"]}
        }));
        made.unwrap()
    }

    fn question() -> VendorQuestion {
        let made = serde_json::from_value(json!({
            "points": ["Example warns that programs make mistakes."],
            "links": [{"label": "Terms", "address": "https://example.com/terms"}],
            "choice": {"label": "Share", "about": "Example keeps what you say.", "reach": "It applies everywhere."}
        }));
        made.unwrap()
    }

    #[test]
    fn a_page_names_its_words_and_only_known_keys() {
        assert_eq!(problems(&[page()]), Vec::<String>::new());
        let changes: [fn(&mut Page); 7] = [
            |one| one.press = "/quit\r".into(),
            |one| one.shows.clear(),
            |one| one.shows = vec!["two  spaces".into()],
            |one| one.name = "Terms".into(),
            |one| one.checkbox.as_mut().unwrap().moves = vec!["delete".into()],
            |one| one.checkbox.as_mut().unwrap().moves.clear(),
            |one| one.checkbox.as_mut().unwrap().ticked = "[ticked]".into(),
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut one = page();
            change(&mut one);
            assert_eq!(problems(&[one]).len(), 1, "change {index}");
        }
        assert_eq!(
            problems(&[page(), page()]).len(),
            2,
            "one name twice, and two questions"
        );
    }

    #[test]
    fn a_question_has_points_links_and_a_choice() {
        assert_eq!(question().problems(), Vec::<String>::new());
        let changes: [fn(&mut VendorQuestion); 4] = [
            |one| one.points.clear(),
            |one| one.links.clear(),
            |one| one.links[0].address = "http://example.com".into(),
            |one| one.choice.reach = String::new(),
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut one = question();
            change(&mut one);
            assert_eq!(one.problems().len(), 1, "change {index}");
        }
    }
}
