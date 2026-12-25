use super::{fold, particle, suffix};

const FAMILY_FIRST_LANGUAGES: [&str; 5] = ["hu", "ja", "ko", "vi", "zh"];
const FAMILY_FIRST_NAMES: [&str; 48] = [
    "bui", "cai", "cao", "chen", "cheng", "choi", "chung", "deng", "dang", "duong", "feng", "gao", "guo", "hoang",
    "hsu", "hu", "huang", "huynh", "jiang", "jung", "kang", "kim", "kwon", "lam", "liang", "liu", "luo", "ma", "mao",
    "ngo", "nguyen", "peng", "pham", "phan", "shen", "tang", "tran", "tsai", "vu", "wang", "wu", "xie", "xu", "yang",
    "yoon", "zhang", "zhao", "zhou",
];
const NOT_A_PERSON: [&str; 58] = [
    "ab",
    "ag",
    "anon",
    "anonymous",
    "association",
    "author",
    "authors",
    "books",
    "bv",
    "church",
    "co",
    "comics",
    "committee",
    "company",
    "corp",
    "corporation",
    "council",
    "department",
    "editions",
    "editor",
    "editors",
    "foundation",
    "gmbh",
    "group",
    "illustrator",
    "inc",
    "incorporated",
    "institute",
    "library",
    "limited",
    "llc",
    "llp",
    "ltd",
    "magazine",
    "media",
    "ministry",
    "museum",
    "nv",
    "oy",
    "plc",
    "press",
    "publishers",
    "publishing",
    "sa",
    "sarl",
    "society",
    "spa",
    "srl",
    "staff",
    "studio",
    "studios",
    "team",
    "translator",
    "university",
    "unknown",
    "various",
    "verlag",
    "writers",
];
const JOINING: [&str; 7] = ["and", "e", "et", "och", "og", "und", "y"];
const MOST_GIVEN_NAMES: usize = 4;
const MOST_FAMILY_NAMES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub name: String,
    pub sort: Option<String>,
}

pub fn shown(name: &str, filed_as: Option<&str>, language: Option<&str>) -> Shown {
    let sort = filed_as.map(str::trim).filter(|sort| !sort.is_empty());
    if !name.contains(',') {
        return Shown {
            name: name.to_owned(),
            sort: sort.filter(|sort| *sort != name).map(str::to_owned),
        };
    }
    if let Some(plain) = sort.filter(|sort| !sort.contains(',') && same_words(sort, name)) {
        return Shown {
            name: plain.to_owned(),
            sort: Some(name.to_owned()),
        };
    }
    match turned(name, language) {
        Some(turned) => Shown {
            name: turned,
            sort: Some(sort.filter(|sort| sort.contains(',')).unwrap_or(name).to_owned()),
        },
        None => Shown {
            name: name.to_owned(),
            sort: sort.filter(|sort| *sort != name).map(str::to_owned),
        },
    }
}

fn same_words(a: &str, b: &str) -> bool {
    let words = |name: &str| {
        let folded = fold(name);
        let mut words = folded.split(' ').map(str::to_owned).collect::<Vec<_>>();
        words.sort_unstable();
        words
    };
    words(a) == words(b)
}

fn turned(name: &str, language: Option<&str>) -> Option<String> {
    let (family, given) = name.split_once(',').filter(|(_, given)| !given.contains(','))?;
    let (family, given) = (words(family), words(given));
    let sure = !language.is_some_and(family_first)
        && name.chars().all(in_a_name)
        && family.iter().chain(&given).all(|word| of_a_person(word))
        && is_family(&family, &given)
        && is_given(&given);
    sure.then(|| format!("{} {}", given.join(" "), family.join(" ")))
}

fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

fn family_first(language: &str) -> bool {
    let primary = language.split(['-', '_']).next().unwrap_or_default();
    FAMILY_FIRST_LANGUAGES
        .iter()
        .any(|known| primary.trim().eq_ignore_ascii_case(known))
}

const fn in_a_name(c: char) -> bool {
    matches!(c, ' ' | '.' | ',' | '-' | '\'' | '\u{2019}' | '\u{300}'..='\u{36f}' | 'a'..='z' | 'A'..='Z')
        || matches!(c, '\u{c0}'..='\u{24f}' | '\u{370}'..='\u{52f}' | '\u{1e00}'..='\u{1fff}')
}

fn of_a_person(word: &str) -> bool {
    let folded = fold(word);
    suffix(word).is_none() && !JOINING.contains(&word) && !NOT_A_PERSON.contains(&folded.as_str())
}

fn full(word: &str) -> bool {
    word.split('.').any(|piece| piece.chars().count() > 1)
}

fn is_family(family: &[&str], given: &[&str]) -> bool {
    match family {
        [] => false,
        [one] => capital(one) && !FAMILY_FIRST_NAMES.contains(&fold(one).as_str()),
        [first, .., last] if particle(first) && !capital(first) => {
            capital(last) && family.len() <= MOST_FAMILY_NAMES + 1
        }
        [first, .., last] => {
            capital(first)
                && capital(last)
                && family.len() <= MOST_FAMILY_NAMES
                && given.iter().filter(|word| full(word)).count() <= 1
        }
    }
}

fn is_given(given: &[&str]) -> bool {
    given.len() <= MOST_GIVEN_NAMES && given.first().is_some_and(|word| capital(word) && !particle(word))
}

fn capital(word: &str) -> bool {
    word.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_uppercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(name: &str) -> String {
        shown(name, None, Some("en")).name
    }

    fn stays(names: &[&str]) {
        for name in names {
            let said = Shown {
                name: (*name).to_owned(),
                sort: None,
            };
            assert_eq!(shown(name, None, Some("en")), said, "{name}");
            assert_eq!(shown(name, Some(name), Some("en")), said, "{name}");
        }
    }

    #[test]
    fn a_plain_name_is_shown_and_the_other_sorts() {
        let found = shown("Mae Linden", Some("Linden, Mae"), Some("en"));
        assert_eq!(
            (found.name.as_str(), found.sort.as_deref()),
            ("Mae Linden", Some("Linden, Mae"))
        );
        assert_eq!(shown("Mae Linden", None, None).sort, None);
        assert_eq!(shown("Mae Linden", Some("Mae Linden"), None).sort, None);
    }

    #[test]
    fn a_plain_name_in_the_place_of_the_sort_name_is_used() {
        for (name, given) in [("Linden, Mae", "Mae Linden"), ("Mao, Zedong", "Mao Zedong")] {
            let found = shown(name, Some(given), Some("en"));
            assert_eq!((found.name.as_str(), found.sort.as_deref()), (given, Some(name)));
        }
        assert_eq!(shown("Linden, Mae", Some("Tom Reed"), None).name, "Mae Linden");
    }

    #[test]
    fn a_family_name_put_first_is_turned_round_and_sorts() {
        for (name, wanted) in [
            ("Linden, Mae", "Mae Linden"),
            ("Quillon, J. R. R.", "J. R. R. Quillon"),
            ("Le Guin, Ursula K.", "Ursula K. Le Guin"),
            ("van der Veld, Anna Maria", "Anna Maria van der Veld"),
            ("Beethoven, Ludwig van", "Ludwig van Beethoven"),
            ("O'Neil, Jean-Luc", "Jean-Luc O'Neil"),
            ("Éluard, Émile", "Émile Éluard"),
            ("Морской, Лев", "Лев Морской"),
            ("Lee, Harper", "Harper Lee"),
            ("García Márquez, Gabriel", "Gabriel García Márquez"),
            ("Vargas Llosa, Mario", "Mario Vargas Llosa"),
            ("Pérez-Reverte, Arturo", "Arturo Pérez-Reverte"),
            ("Conan Doyle, Arthur", "Arthur Conan Doyle"),
            ("Conan Doyle, Arthur I.", "Arthur I. Conan Doyle"),
            ("Linden, E. Y.", "E. Y. Linden"),
        ] {
            for filed in [None, Some(name)] {
                let found = shown(name, filed, Some("en-GB"));
                assert_eq!((found.name.as_str(), found.sort.as_deref()), (wanted, Some(name)));
            }
        }
    }

    #[test]
    fn a_name_with_an_ending_stays() {
        stays(&[
            "King, Jr.",
            "Tom Ellison, Jr.",
            "King, Martin Luther, Jr.",
            "Ellison, Tom III",
            "Ellison, PhD",
        ]);
    }

    #[test]
    fn several_authors_in_one_field_stay() {
        stays(&[
            "Mae Linden, Tom Reed",
            "Terry Pratchett, Neil Gaiman",
            "Linden, Mae; Reed, Tom",
            "Linden, Mae & Reed, Tom",
            "Linden, Mae and Tom",
            "Linden, Mae, Reed, Tom",
            "Van Morrow, Tom Reed",
        ]);
    }

    #[test]
    fn what_is_not_a_person_stays() {
        stays(&[
            "Penguin Books, Ltd",
            "Penguin, Ltd.",
            "Oxford, University Press",
            "Author, Unknown",
            "Linden, Mae (Editor)",
            "Linden, 1952",
            "Linden,",
            ", Mae",
        ]);
    }

    #[test]
    fn a_family_name_that_belongs_first_stays_first() {
        stays(&["Mao, Zedong", "Nguyễn, Du", "Kim, Mae", "村上, 春樹"]);
        for language in ["hu", "ja-JP", "zh", "ko", "vi"] {
            assert_eq!(shown("Nagy, Mae", None, Some(language)).name, "Nagy, Mae", "{language}");
        }
        assert_eq!(plain("Nagy, Mae"), "Mae Nagy");
    }

    #[test]
    fn an_unsure_name_stays() {
        stays(&["García Márquez, Gabriel José", "Ada Wren of Linden, Mae", "linden, mae"]);
    }
}
