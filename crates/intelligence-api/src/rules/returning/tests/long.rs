use super::*;

fn long_book(chapters: i32, line: &str) -> Material {
    let sections: Vec<(String, String)> = (1..=chapters)
        .map(|chapter| {
            let line = format!("Mara walked to house {chapter}{line}");
            (
                format!("c{chapter}"),
                format!("Chapter {chapter}: Part {chapter}\n{line}\n{line}\n{line}"),
            )
        })
        .collect();
    let end = format!("c{chapters}");
    let whole = ask_scope(&sections, &HashMap::new(), Some((&end, i32::MAX)), &[]).unwrap();
    material(&whole, &Numbers::default(), "Long").unwrap()
}

fn told_of(given: &Material, chapter: i32) -> usize {
    let own = given.passages.iter().filter(|one| one.chapter == chapter);
    own.map(|one| one.text.len()).sum()
}

#[test]
fn a_long_book_shortens_its_chapters_and_leaves_none_out() {
    let short = format!(". {}", FILLER.repeat(12));
    let endless = format!(" {}", "and then went on along the wet grey shore ".repeat(30));
    let dense = "\u{5B57}\u{20000}".repeat(400);
    for (chapters, line) in [
        (150, &short),
        (150, &endless),
        (150, &dense),
        (199, &endless),
        (199, &dense),
    ] {
        let given = long_book(chapters, line);
        let sent: usize = given.passages.iter().map(|one| one.text.len()).sum();
        assert!(sent <= 28_000, "{chapters}: {sent}");
        for chapter in 1..=chapters {
            assert!(told_of(&given, chapter) > 60, "chapter {chapter} of {chapters}");
        }
        assert!(!given.instructions.contains("left out"));
        let texts = given.passages.iter().map(|one| String::from_utf16(&one.text));
        assert!(texts.into_iter().all(|text| text.is_ok()), "no sign is cut in two");
    }
    let given = long_book(150, &endless);
    let far = told_of(&given, 1);
    assert!((60..200).contains(&far), "{far}");
    assert!(
        (2..140).all(|chapter| told_of(&given, chapter).abs_diff(far) < 30),
        "evenly"
    );
    assert!(told_of(&given, 147) > 3 * far, "the nearest are shortened last");
}

#[test]
fn a_chapter_kept_as_one_passage_tells_its_opening_and_its_ending() {
    let chapter = |at: i32| {
        format!(
            "Chapter {at}.\nMara, {}woke in house {at}. {}She slept in barn {at}.",
            "who never slept well in a strange bed, ".repeat(9),
            FILLER.repeat(60)
        )
    };
    let sections: Vec<(String, String)> = (1..=3).map(|at| (format!("c{at}"), chapter(at))).collect();
    let size = int(sections[0].1.len());
    let halves = |(href, _): &(String, String)| (href.clone(), vec![(0, size / 2), (size / 2, size)]);
    let whole = |(href, _): &(String, String)| (href.clone(), vec![(0, size)]);
    let told = |spans: &HashMap<String, Vec<(i32, i32)>>, end: i32| {
        let limit = ask_scope(&sections, spans, Some(("c3", end)), &[]).unwrap();
        let given = material(&limit, &Numbers::default(), "Barns").unwrap();
        for at in [1, 2] {
            assert!(given.prompt.contains(&format!("woke in house {at}.")), "{at}");
            assert!(given.prompt.contains(&format!("She slept in barn {at}.")), "{at}");
        }
        assert!(!given.prompt.contains("barn 3"), "it is still ahead");
        given
    };
    told(&sections.iter().map(whole).collect(), size - 30);
    let given = told(&sections.iter().map(halves).collect(), size / 2 + 90);
    let last = given.prompt.split("# The last pages").nth(1).unwrap();
    assert!((3_000..4_200).contains(&last.len()), "{}", last.len());
    assert!(given.prompt.contains("woke in house 3."));
}

#[test]
fn a_book_too_long_for_that_says_what_is_left_out() {
    let given = long_book(300, &format!(". {}", FILLER.repeat(12)));
    let sent: usize = given.passages.iter().map(|one| one.text.len()).sum();
    assert!((20_000..=28_000).contains(&sent), "{sent}");
    let first = given.passages[0].chapter;
    assert!((95..=105).contains(&first), "{first}");
    assert!((first..=300).all(|chapter| told_of(&given, chapter) > 0));
    let rules = given.instructions.split("The fields").next().unwrap();
    assert!(rules.contains("everything before passage 1 is left out. You don't know what happens there."));
}
