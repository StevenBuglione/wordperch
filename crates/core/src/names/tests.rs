use super::fold::fold_fully;
use super::*;

fn key(name: &str) -> (char, String) {
    let filed = filed(name);
    (filed.letter, filed.key)
}

fn split(texts: &[&str]) -> (Vec<String>, bool) {
    let found = people(texts);
    (found.names, found.sure)
}

#[test]
fn one_person_is_filed_by_surname() {
    for (name, letter, filed) in [
        ("Mae Linden", 'L', "linden mae"),
        ("Linden, Mae", 'L', "linden mae"),
        ("J. R. Quillon", 'Q', "quillon j r"),
        ("Quillon, J.R.", 'Q', "quillon j r"),
        ("Ruth K. Le Marsh", 'L', "le marsh ruth k"),
        ("Le Marsh, Ruth K.", 'L', "le marsh ruth k"),
        ("Anna van der Veld", 'V', "van der veld anna"),
        ("De La Torre", 'D', "de la torre"),
        ("Van Hollis", 'H', "hollis van"),
        ("Tom Ellison Jr.", 'E', "ellison tom jr"),
        ("Tom Ellison, Jr.", 'E', "ellison tom jr"),
        ("Ellison, Tom, III", 'E', "ellison tom iii"),
        ("Ada Wren-Beck", 'W', "wren beck ada"),
        ("Ada Wren (Editor)", 'W', "wren ada"),
        ("Homeros", 'H', "homeros"),
    ] {
        assert_eq!(key(name), (letter, filed.to_owned()), "{name}");
    }
}

#[test]
fn the_short_way_files_a_name_like_the_full_one() {
    let firsts = [
        "", "Mae", "J.R.", "J.-P.", "J. R.", "Jean-Luc", "D'Arcy", "Van", "de la", "'t", "7",
    ];
    let families = [
        "Linden",
        "O'Neil",
        "St. Abel",
        "van der Veld",
        "Wren-Beck",
        "X",
        "47",
        "-Marsh-",
        "Le",
    ];
    let endings = ["", " Jr.", " III", " Ph.D.", " J.R.", " Esquire"];
    for first in firsts {
        for family in families {
            for ending in endings {
                let name = format!(" {first}  {family}{ending} ");
                assert_eq!(simple_key(&name), Some(full_key(&name)), "{name}");
            }
        }
    }
    for other in [
        "",
        " - ",
        "..",
        "Wren, Ada",
        "Ada and Owen",
        "Ada & Owen",
        "Лев Морской",
        "Ada (Editor)",
        "J.-. Abel",
    ] {
        assert_eq!(simple_key(other), None, "{other}");
    }
}

#[test]
fn the_short_way_folds_every_latin_letter_like_the_full_one() {
    let mut quick = 0;
    for letter in '\u{80}'..='\u{24F}' {
        for name in [
            format!("{letter}"),
            format!("Mae {letter}rden"),
            format!("{letter}. Lind{letter}n"),
        ] {
            if let Some(key) = simple_key(&name) {
                assert_eq!(key, full_key(&name), "{name}");
                quick += 1;
            }
        }
        let text = format!("a{letter}b {letter}");
        assert_eq!(fold(&text), fold_fully(&text), "{text}");
    }
    assert_eq!(quick, 3 * (0x17F - 0xC0 + 1 - 8));
}

#[test]
fn several_people_are_filed_as_written() {
    assert_eq!(key("Ada Wren & Owen Beck"), ('A', "ada wren owen beck".to_owned()));
    assert_eq!(key("Ada Wren and Owen Beck").0, 'A');
}

#[test]
fn accents_fold_and_everything_else_goes_last() {
    assert_eq!(key("Émile Éluard"), ('E', "eluard emile".to_owned()));
    assert_eq!(key("Jens Ørsted").0, 'O');
    assert_eq!(key("Ewa Łuczak").0, 'L');
    for other in ["Лев Морской", "山田太郎", "Agent 47", "!!!"] {
        assert_eq!(key(other).0, OTHER_LETTER, "{other}");
    }
    let mut names = ["山田太郎", "Zed Zimmer", "Agent 47", "Élan Abel"].map(filed);
    names.sort_by(|a, b| a.order().cmp(&b.order()));
    assert_eq!(names.map(|name| name.letter), ['A', 'Z', '#', '#']);
}

#[test]
fn people_are_told_apart_only_where_that_is_certain() {
    let both = vec!["Ada Wren".to_owned(), "Owen Beck".to_owned()];
    for text in [
        "Ada Wren & Owen Beck",
        "Ada Wren and Owen Beck",
        "Ada Wren; Owen Beck",
        "Ada Wren / Owen Beck",
    ] {
        assert_eq!(split(&[text]), (both.clone(), true), "{text}");
    }
    assert_eq!(split(&["Ada Wren", "Owen Beck & ADA WREN"]), (both, true));
    assert_eq!(split(&["Wren, Ada; Beck, Owen"]).0, ["Wren, Ada", "Beck, Owen"]);
    for text in [
        "Ada Wren, Owen Beck, and Mae Linden",
        "Ada Wren, Owen Beck & Mae Linden",
        "Ada Wren, Owen Beck, Mae Linden",
    ] {
        assert_eq!(split(&[text]).0, ["Ada Wren", "Owen Beck", "Mae Linden"], "{text}");
        assert!(split(&[text]).1, "{text}");
    }
    for one in [
        "Wren, Ada",
        "Smith, Jones",
        "Le Marsh, Ruth K.",
        "Tom Ellison, Jr.",
        "Ellison, Tom, Jr.",
    ] {
        assert_eq!(split(&[one]), (vec![one.to_owned()], true), "{one}");
    }
    for unsure in ["Ada Wren, Owen Beck", "Ada and Owen Wren", "Wren, Ada, Beck, Owen"] {
        assert_eq!(split(&[unsure]), (vec![unsure.to_owned()], false), "{unsure}");
    }
}

#[test]
fn initials_stay_apart_from_full_names() {
    assert_eq!(parts("M. Ellison").given, [Given::Initial('m')]);
    assert_eq!(parts("Ellison, Mara").given, [Given::Full("mara".to_owned())]);
    assert_eq!(parts("J.R. Quillon").given, [Given::Initial('j'), Given::Initial('r')]);
    assert_eq!(parts("Jean-Luc Abel").given, [Given::Full("jean luc".to_owned())]);
    assert_eq!(parts("[Illustrator]").surname, "illustrator");
}

#[test]
fn folding_never_leaves_a_name_empty() {
    assert_eq!(fold("  Café  O'Neil—Straße "), "cafe oneil strasse");
    assert_eq!(fold(" !!! "), "!!!");
    assert_eq!(fold("  "), "");
}

#[test]
fn titles_are_filed_without_their_article() {
    let filed = |title: &str| {
        let found = filed_title(title);
        (found.letter, found.key)
    };
    assert_eq!(filed("The Harbour"), ('H', "harbour".to_owned()));
    assert_eq!(filed("An Édition"), ('E', "edition".to_owned()));
    assert_eq!(filed("Another"), ('A', "another".to_owned()));
    assert_eq!(filed("A"), ('A', "a".to_owned()));
    assert_eq!(filed("1911"), (OTHER_LETTER, "1911".to_owned()));
}

#[test]
fn a_sortable_name_orders_as_bytes_like_its_letter_and_key() {
    let mut titles = [
        "Яблоки",
        "Zoo",
        "Échos",
        "Echo",
        "éclair",
        "Eclipse",
        "1984",
        "Echo Bay",
        "Écho",
        "Ångström",
        "apple",
    ];
    titles.sort_by_cached_key(|title| filed_title(title).sortable());
    assert_eq!(
        titles,
        [
            "Ångström",
            "apple",
            "Echo",
            "Écho",
            "Echo Bay",
            "Échos",
            "éclair",
            "Eclipse",
            "Zoo",
            "1984",
            "Яблоки",
        ]
    );
}

#[test]
fn plain_letters_fold_the_same_way_with_and_without_the_short_way() {
    for name in [
        "",
        "  ",
        " !!! ",
        "'",
        "O'Neil",
        "--Mr. X--  and `Co`",
        "a'",
        " 1984: a novel ",
        "Wren's Atlas, vol. 2",
        "\u{b}x\u{1f}y",
    ] {
        assert_eq!(fold(name), fold_fully(name), "{name:?}");
    }
}

#[test]
fn a_sortable_name_stops_after_sixty_letters() {
    assert_eq!(filed_as(fold(&"é".repeat(90))).sortable(), "e".repeat(60));
    assert_eq!(
        filed_as(fold(&"漢".repeat(90))).sortable(),
        format!("~{}", "漢".repeat(60))
    );
}
