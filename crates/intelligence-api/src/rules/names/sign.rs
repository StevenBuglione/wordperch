use std::collections::{HashMap, HashSet};

use super::{Hit, PLACE_WORDS, not_name};
use crate::rules::text::string;

const NEAR: usize = 5;
const FAR: usize = 80;
const LEAST: usize = 2;
const LEAST_WITHOUT_A_SURE_ONE: usize = 3;

const WITHIN: &[&str] = &[
    "in", "at", "into", "across", "through", "near", "around", "beyond", "towards", "toward",
];
const REACHING: &[&str] = &["reach", "reached", "visit", "visited"];
const LIVING: &[&str] = &[
    "live", "lives", "lived", "living", "dwelt", "born", "died", "buried", "stay", "stayed", "staying", "settled",
    "slept", "arrive", "arrives", "arrived", "arriving", "arrival", "landed", "resided", "house", "lodgings",
];
const MOVING: &[&str] = &[
    "go",
    "goes",
    "going",
    "went",
    "gone",
    "come",
    "comes",
    "coming",
    "came",
    "walk",
    "walked",
    "walking",
    "ride",
    "rode",
    "riding",
    "drive",
    "drove",
    "driven",
    "driving",
    "run",
    "ran",
    "return",
    "returned",
    "returning",
    "hurried",
    "fled",
    "marched",
];
const ONLY_BETWEEN_PLACES: &[&str] = &[
    "road",
    "miles",
    "mile",
    "leagues",
    "journey",
    "voyage",
    "travel",
    "travels",
    "travelled",
    "traveled",
    "travelling",
    "traveling",
    "sail",
    "sailed",
    "sailing",
    "coach",
    "train",
    "ship",
    "ferry",
    "imported",
];
const LANDS: &[&str] = &[
    "city",
    "town",
    "village",
    "port",
    "harbour",
    "harbor",
    "parish",
    "county",
    "province",
    "kingdom",
    "republic",
    "island",
    "islands",
    "isle",
    "coast",
    "coasts",
    "shore",
    "shores",
    "streets",
    "suburbs",
    "outskirts",
    "gates",
    "mountains",
    "plains",
    "deserts",
    "forests",
    "rivers",
    "lakes",
    "caves",
    "north",
    "south",
    "east",
    "west",
    "northern",
    "southern",
    "eastern",
    "western",
    "neighbourhood",
    "neighborhood",
    "inhabitants",
    "natives",
    "climate",
    "map",
    "flora",
    "fauna",
];
const LAND_NAMES: &[&str] = &[
    "Street", "Road", "Avenue", "Square", "Bay", "Island", "Islands", "River", "County", "City", "Town", "Abbey",
];
const COUNTRIES: &[&str] = &[
    "Africa",
    "America",
    "Asia",
    "Europe",
    "Australia",
    "Argentina",
    "Austria",
    "Belgium",
    "Bolivia",
    "Brazil",
    "Britain",
    "Bulgaria",
    "Burma",
    "Canada",
    "Ceylon",
    "Chile",
    "China",
    "Colombia",
    "Denmark",
    "Ecuador",
    "Egypt",
    "England",
    "Ethiopia",
    "Finland",
    "France",
    "Germany",
    "Greece",
    "Holland",
    "Hungary",
    "Iceland",
    "India",
    "Indonesia",
    "Iran",
    "Iraq",
    "Ireland",
    "Italy",
    "Japan",
    "Korea",
    "Lebanon",
    "Malaysia",
    "Mexico",
    "Morocco",
    "Nepal",
    "Netherlands",
    "Nigeria",
    "Norway",
    "Pakistan",
    "Persia",
    "Peru",
    "Poland",
    "Portugal",
    "Prussia",
    "Romania",
    "Russia",
    "Scotland",
    "Siberia",
    "Sicily",
    "Spain",
    "Sweden",
    "Switzerland",
    "Syria",
    "Thailand",
    "Turkey",
    "Ukraine",
    "Uruguay",
    "Venezuela",
    "Vietnam",
    "Wales",
    "Zealand",
];
const WRITINGS: &[&str] = &[
    "work",
    "works",
    "essay",
    "essays",
    "poem",
    "poems",
    "poetry",
    "verse",
    "verses",
    "writings",
    "plays",
    "prose",
    "novel",
    "novels",
    "satire",
    "satires",
    "sonnet",
    "sonnets",
    "ode",
    "odes",
    "tragedies",
    "comedies",
    "style",
    "genius",
    "wit",
    "line",
    "lines",
    "passage",
    "passages",
    "page",
    "pages",
    "quotation",
    "quotations",
    "read",
    "reads",
    "reading",
    "quoted",
    "quoting",
    "quotes",
    "written",
    "edition",
    "volume",
    "volumes",
];
const SAYING: &[&str] = &[
    "say", "says", "said", "write", "writes", "wrote", "written", "tells", "told", "remarks", "remarked", "observes",
    "observed", "thinks", "thought", "argues", "argued", "believes", "believed", "calls", "called", "asked", "replied",
    "answered",
];
const HELPING: &[&str] = &["has", "had", "have", "also", "himself", "herself"];
const LOOKING: &[&str] = &[
    "look",
    "looks",
    "looked",
    "looking",
    "laugh",
    "laughs",
    "laughed",
    "laughing",
    "smile",
    "smiled",
    "smiling",
    "stare",
    "stared",
    "staring",
    "glance",
    "glanced",
    "glancing",
    "angry",
    "believe",
    "believed",
    "trust",
    "trusted",
    "confide",
    "confided",
    "interest",
    "interested",
    "disappointed",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Sign {
    APlace,
    Likely(String),
    Fitting,
    APerson,
    Listed,
    Nothing,
}

fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

fn a_name(word: &str) -> bool {
    let word = bare(word);
    word.chars().next().is_some_and(char::is_uppercase) && !not_name(word)
}

fn joins(word: &str) -> bool {
    matches!(word, "and" | "or" | "&")
}

fn ends_a_sentence(word: &str) -> bool {
    word.ends_with(['.', '!', '?', ';', ':', '”', '"'])
}

fn listed(before: &[&str], after: &[&str]) -> bool {
    let (last, second) = match before {
        [.., second, last] => (*last, *second),
        [last] => (*last, ""),
        [] => ("", ""),
    };
    let led = (joins(last) && a_name(second)) || (last.ends_with(',') && a_name(last));
    let followed = matches!(after, [join, next, ..] if joins(join) && a_name(next));
    led || followed
}

fn says(after: &[&str]) -> bool {
    let spoken = after.iter().find(|word| !HELPING.contains(word));
    spoken.is_some_and(|word| SAYING.contains(&bare(word)))
}

fn leading(lead: &str) -> Vec<&str> {
    let within = lead.split_whitespace().rev().take_while(|word| !ends_a_sentence(word));
    let mut before: Vec<&str> = within.take(NEAR + 1).collect();
    before.reverse();
    before
}

fn following(rest: &str) -> Vec<&str> {
    let next = rest.strip_prefix(' ').unwrap_or_default();
    next.split_whitespace().take(3).collect()
}

fn read(lead: &str, rest: &str) -> Sign {
    let (before, after) = (leading(lead), following(rest));
    let (last, earlier) = before
        .split_last()
        .map_or(("", [].as_slice()), |(last, earlier)| (*last, earlier));
    let word = last.to_lowercase();
    let word = word.as_str();
    if !PLACE_WORDS.contains(&word) && says(&after) {
        return Sign::APerson;
    }
    let near = |of: &[&str]| {
        earlier
            .iter()
            .any(|one| of.contains(&bare(one).to_lowercase().as_str()))
    };
    let next_to = |of: &[&str]| earlier.last().is_some_and(|one| of.contains(one));
    let leads = matches!(word, "to" | "from");
    let mut since_a_name = earlier.iter().rev().take_while(|one| !a_name(one));
    let written = since_a_name.any(|one| WRITINGS.contains(&bare(one)));
    if written && (leads || matches!(word, "in" | "of" | "by")) {
        return Sign::APerson;
    }
    if WITHIN.contains(&word) && near(LOOKING) {
        return Sign::Nothing;
    }
    let sure = (matches!(word, "in" | "at" | "near") && near(LIVING))
        || (leads && near(ONLY_BETWEEN_PLACES))
        || (word == "for" && near(&["sailed", "sail", "sailing"]))
        || (word == "of" && next_to(LANDS));
    if sure {
        return Sign::APlace;
    }
    if WITHIN.contains(&word) || REACHING.contains(&word) || (leads && near(MOVING)) {
        return Sign::Likely(word.to_owned());
    }
    if listed(&before, &after) {
        return Sign::Listed;
    }
    if PLACE_WORDS.contains(&word) {
        return Sign::Fitting;
    }
    Sign::Nothing
}

impl Sign {
    pub(super) fn of(text: &[u16], start: usize, end: usize) -> Self {
        let lead = string(text.get(start.saturating_sub(FAR)..start).unwrap_or_default());
        let rest = string(text.get(end..text.len().min(end + FAR)).unwrap_or_default());
        read(&lead, &rest)
    }
}

#[derive(Debug, Default)]
struct Signs<'a> {
    sure: usize,
    likely: usize,
    kinds: HashSet<&'a str>,
    fitting: usize,
    a_person: usize,
    nothing: usize,
}

impl<'a> Signs<'a> {
    fn count(&mut self, sign: &'a Sign) {
        match sign {
            Sign::APlace => self.sure += 1,
            Sign::Likely(word) => {
                self.likely += 1;
                self.kinds.insert(word);
            }
            Sign::Fitting => self.fitting += 1,
            Sign::APerson => self.a_person += 1,
            Sign::Nothing => self.nothing += 1,
            Sign::Listed => {}
        }
    }

    fn a_place(&self, name: &str) -> bool {
        let placed = self.sure + self.likely;
        let last = name.rsplit_once(' ').map(|(_, last)| last);
        let called_so =
            last.is_some_and(|last| LAND_NAMES.contains(&last)) || COUNTRIES.contains(&last.unwrap_or(name));
        let enough = if self.sure > 0 || called_so {
            placed >= LEAST
        } else {
            placed >= LEAST_WITHOUT_A_SURE_ONE && self.kinds.len() > 1
        };
        enough && self.a_person * 3 < placed && placed + self.fitting > self.nothing + self.a_person
    }
}

pub(super) fn places(hits: &[Hit]) -> HashSet<String> {
    let mut signs: HashMap<&str, Signs<'_>> = HashMap::new();
    for hit in hits {
        signs.entry(hit.name.as_str()).or_default().count(&hit.sign);
    }
    let placed = signs.into_iter().filter(|(name, signs)| signs.a_place(name));
    placed.map(|(name, _)| name.to_owned()).collect()
}
