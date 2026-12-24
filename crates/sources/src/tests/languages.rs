use super::*;

fn in_languages(languages: &[&str]) -> PersonRecord {
    let mut record = told("encyclopedia", "CC0");
    record.biographies = languages
        .iter()
        .map(|language| CreditedText {
            text: format!("Ann Reed in {language}"),
            language: Some((*language).to_owned()),
            credit: credit("CC0"),
        })
        .collect();
    record
}

fn house() -> House {
    let mut house = House::new();
    if let Some(people) = house.sources[0].people.as_mut() {
        people.languages = vec!["en".to_owned(), "es".to_owned()];
    }
    house.catalogued();
    house
}

impl House {
    fn read_in(&self, language: &str, now: i64) {
        Sources::read_in(&self.db, &[language], now).unwrap();
    }

    fn told_in(&self, languages: &[&str], now: i64) -> Question {
        let (source, question) = self.asked(now, Answer::Found(vec![in_languages(languages)]));
        assert_eq!(source, "encyclopedia");
        question
    }

    fn settled(&self, now: i64) {
        assert_eq!(self.next(now), None);
        self.db.execute("UPDATE person_record SET portrait=NULL", []).unwrap();
        assert!(!self.due(now));
        let progress = Sources::progress(&self.db, std::slice::from_ref(&self.writer), &self.sources(), now);
        assert_eq!(progress.unwrap().waiting, 0);
    }
}

#[test]
fn english_alone_is_asked_for_until_a_reader_uses_another_language() {
    let house = house();
    assert_eq!(house.told_in(&["en"], NOW), read("q", "Q1", &["en"], None));
    house.settled(NOW);
}

#[test]
fn a_new_language_is_asked_for_once_and_what_was_known_stays() {
    let house = house();
    house.told_in(&["en"], NOW);
    house.settled(NOW);
    house.read_in("en", NOW);
    house.read_in("es", NOW);
    assert!(house.due(NOW));
    assert_eq!(house.told_in(&["es"], NOW), read("q", "Q1", &["es"], None));
    assert_eq!(house.biographies(), ["Ann Reed in es", "Ann Reed in en"]);
    house.settled(NOW);
    let later = NOW + 180 * DAY;
    house.read_in("en", later);
    house.read_in("es", later);
    assert_eq!(house.told_in(&["es"], later), read("q", "Q1", &["es", "en"], None));
    assert_eq!(house.biographies(), ["Ann Reed in es"]);
}

#[test]
fn english_comes_second_and_only_when_the_readers_language_is_missing() {
    let house = house();
    house.read_in("es", NOW);
    assert_eq!(house.told_in(&["en"], NOW), read("q", "Q1", &["es"], Some("en")));
    house.settled(NOW);
    house.read_in("en", NOW);
    house.settled(NOW);

    let house = self::house();
    house.read_in("es", NOW);
    house.told_in(&["es"], NOW);
    house.settled(NOW);
    house.read_in("en", NOW);
    assert_eq!(house.told_in(&["en"], NOW), read("q", "Q1", &["en"], None));
    house.settled(NOW);
}

#[test]
fn a_language_that_was_not_asked_for_is_left_out() {
    let house = house();
    house.told_in(&["fr", "en", "es"], NOW);
    assert_eq!(house.biographies(), ["Ann Reed in en"]);
}

#[test]
fn a_failed_question_about_a_new_language_waits_like_any_other() {
    let house = house();
    house.told_in(&["en"], NOW);
    house.read_in("es", NOW);
    let ask = house.next(NOW).unwrap();
    house.answer(&ask, Answer::Failed("down".to_owned()), NOW);
    house.settled(NOW);
    assert_eq!(house.biographies(), ["Ann Reed in en"]);
    assert_eq!(
        house.next(NOW + DAY).map(|ask| ask.source),
        Some("encyclopedia".to_owned())
    );
}

#[test]
fn only_the_apps_languages_are_kept_and_one_nobody_uses_is_let_go() {
    let house = House::new();
    let kept = || -> Vec<(String, i64)> {
        let mut rows = house
            .db
            .prepare("SELECT language, used_at FROM reader_language ORDER BY language")
            .unwrap();
        let rows = rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    };
    for language in ["es", "fr", ""] {
        house.read_in(language, NOW);
    }
    house.read_in("es", NOW + 60);
    assert_eq!(kept(), [("es".to_owned(), NOW)]);
    house.read_in("en", NOW + 90 * DAY - 1);
    assert_eq!(kept().len(), 2);
    house.read_in("en", NOW + 90 * DAY);
    assert_eq!(kept(), [("en".to_owned(), NOW + 90 * DAY - 1)]);
}
