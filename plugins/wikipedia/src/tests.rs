use serde_json::{Value, json};
use wordperch_plugin::test_host::{Recorded, TestHost};

use super::*;

const PORTRAIT: &str = "Jane Austen (1810).jpg";

fn claim(value: &Value, rank: &str) -> Value {
    json!({"mainsnak": {"snaktype": "value", "datavalue": {"value": value}}, "rank": rank})
}

fn date(time: &str, precision: u32) -> Value {
    json!({"time": format!("+{time}T00:00:00Z"), "precision": precision})
}

fn austen() -> Value {
    json!({"entities": {"Q36322": {"id": "Q36322",
    "labels": {"mul": {"language": "mul", "value": "Jane Austen"}},
    "aliases": {"en": [{"language": "en", "value": "A Lady"}]},
    "sitelinks": {"enwiki": {"site": "enwiki", "title": "Jane Austen"},
        "eswiki": {"site": "eswiki", "title": "Jane Austen (escritora)"}},
    "claims": {
        "P31": [claim(&json!({"id": "Q5"}), "normal")],
        "P569": [claim(&date("1775-12-16", 11), "preferred"), claim(&date("1774-00-00", 9), "normal")],
        "P570": [claim(&date("1817-07-18", 11), "normal")],
        "P18": [claim(&json!(PORTRAIT), "normal")],
        "P648": [claim(&json!("OL21594A"), "normal")]
    }}}})
}

fn article() -> Value {
    json!({"batchcomplete": true, "query": {
        "pages": [{"pageid": 15782, "title": "Jane Austen", "canonicalurl": "https://en.wikipedia.org/wiki/Jane_Austen",
            "extract": "Jane Austen ( OST-in, AW-stin; 16 December 1775 – 18 July 1817) was an English writer."}],
        "rightsinfo": {"url": "https://creativecommons.org/licenses/by-sa/4.0/deed.en",
            "text": "Creative Commons Attribution-Share Alike 4.0"}}})
}

fn articulo() -> Value {
    json!({"query": {
        "pages": [{"title": "Jane Austen (escritora)", "canonicalurl": "https://es.wikipedia.org/wiki/Jane_Austen",
            "extract": "Jane Austen (Steventon, 16 de diciembre de 1775-Winchester, 18 de julio de 1817) fue una novelista."}],
        "rightsinfo": {"url": "https://creativecommons.org/licenses/by-sa/4.0/deed.es", "text": "Las palabras de otro idioma"}}})
}

fn file(licence: &str) -> Value {
    json!({"query": {"pages": [{"title": "File", "imageinfo": [{
        "thumburl": "https://thumb.wikimedia.org/a/1280px-a.jpg", "thumbwidth": 1200, "thumbheight": 1548,
        "url": "https://upload.wikimedia.org/a.jpg", "descriptionurl": "https://commons.wikimedia.org/wiki/File:A.jpg",
        "extmetadata": {"LicenseShortName": {"value": licence}, "Artist": {"value": "<a href=\"x\">Cassandra Austen</a>"}}
    }]}]}})
}

fn answering(entity: &Value, article: &Value, file: &Value) -> TestHost<Wikipedia> {
    let get = |address: String, body: &Value| Recorded::get(&address, 200, &body.to_string());
    TestHost::new(include_str!("../plugin.json"))
        .with_answer(get(entity::address("Q36322"), entity))
        .with_answer(get(
            entity::search("OL21594A"),
            &json!({"query": {"search": [{"title": "Q36322"}]}}),
        ))
        .with_answer(get(
            entity::search("OL1A"),
            &json!({"query": {"search": [{"title": "Q1"}, {"title": "Q2"}]}}),
        ))
        .with_answer(get(article::address("en", "Jane Austen"), article))
        .with_answer(get(article::address("es", "Jane Austen (escritora)"), &articulo()))
        .with_answer(get(portrait::address(PORTRAIT), file))
}

fn host() -> TestHost<Wikipedia> {
    answering(&austen(), &article(), &file("Public domain"))
}

fn read(kind: &str, value: &str, languages: &[&str], otherwise: Option<&str>) -> Question {
    Question::ReadPerson(PersonLookup {
        identifier: Identifier::new(kind, value),
        languages: languages.iter().map(|one| (*one).to_owned()).collect(),
        otherwise: otherwise.map(str::to_owned),
    })
}

fn by_wikidata() -> Question {
    read(WIKIDATA, "Q36322", &["en"], None)
}

fn by_open_library() -> Question {
    read(OPEN_LIBRARY, "OL21594A", &["en"], None)
}

fn languages(found: &Person) -> Vec<&str> {
    found
        .biographies
        .iter()
        .filter_map(|text| text.language.as_deref())
        .collect()
}

wordperch_plugin::facts_contract!(host, by_wikidata, by_open_library);

fn only(host: &TestHost<Wikipedia>, question: &Question) -> Person {
    match host.ask(question) {
        Step::People(mut people) if people.len() == 1 => people.remove(0),
        step @ (Step::Ask(_) | Step::People(_) | Step::Books(_) | Step::Nothing | Step::Busy(_) | Step::Failed(_)) => {
            panic!("{step:?}")
        }
    }
}

#[test]
fn an_author_has_a_biography_years_and_a_portrait_with_their_terms() {
    for question in [by_wikidata(), by_open_library()] {
        let found = only(&host(), &question);
        assert_eq!(found.names, ["Jane Austen", "A Lady"]);
        assert_eq!(found.born.as_deref(), Some("1775-12-16"));
        assert_eq!(found.died.as_deref(), Some("1817-07-18"));
        assert_eq!(languages(&found), ["en"]);
        let biography = &found.biographies[0];
        assert_eq!(
            biography.text,
            "Jane Austen (16 December 1775 – 18 July 1817) was an English writer."
        );
        assert_eq!(biography.credit.licence.as_deref(), Some("CC BY-SA 4.0"));
        let portrait = found.portrait.unwrap();
        assert_eq!(portrait.credit.licence.as_deref(), Some("Public domain"));
        assert_eq!((portrait.width, portrait.height), (Some(1200), Some(1548)));
        assert!(found.identifiers.contains(&Identifier::new(OPEN_LIBRARY, "OL21594A")));
    }
}

#[test]
fn english_is_read_only_when_it_is_wanted_or_another_language_is_missing() {
    let asked = |entity: &Value, languages: &[&str], otherwise| {
        let question = read(WIKIDATA, "Q36322", languages, otherwise);
        only(&answering(entity, &article(), &file("CC0")), &question)
    };
    let both = austen();
    let spanish = asked(&both, &["es"], Some("en"));
    assert_eq!(languages(&spanish), ["es"]);
    assert_eq!(spanish.biographies[0].credit.licence.as_deref(), Some("CC BY-SA 4.0"));
    assert_eq!(
        spanish.link.as_deref(),
        Some("https://es.wikipedia.org/wiki/Jane_Austen")
    );
    assert_eq!(languages(&asked(&both, &["es", "en"], None)), ["es", "en"]);
    assert_eq!(languages(&asked(&both, &[], None)), Vec::<&str>::new());
    let mut english = austen();
    english["entities"]["Q36322"]["sitelinks"]
        .as_object_mut()
        .unwrap()
        .remove("eswiki");
    assert_eq!(languages(&asked(&english, &["es"], Some("en"))), ["en"]);
    assert_eq!(languages(&asked(&english, &["es"], None)), Vec::<&str>::new());
}

#[test]
fn an_identifier_that_two_records_share_or_that_isnt_a_person_finds_nobody() {
    let shared = read(OPEN_LIBRARY, "OL1A", &["en"], None);
    assert_eq!(host().ask(&shared), Step::Nothing);
    let mut group = austen();
    group["entities"]["Q36322"]["claims"]["P31"] = json!([claim(&json!({"id": "Q16334295"}), "normal")]);
    assert_eq!(
        answering(&group, &article(), &file("CC0")).ask(&by_wikidata()),
        Step::Nothing
    );
    for odd in ["Q", "36322", "Q1|Q2"] {
        assert_eq!(host().ask(&read(WIKIDATA, odd, &["en"], None)), Step::Nothing);
    }
}

#[test]
fn a_record_without_an_article_or_portrait_still_has_its_years() {
    let mut bare = austen();
    let entity = &mut bare["entities"]["Q36322"];
    entity["sitelinks"] = json!({});
    entity["claims"].as_object_mut().unwrap().remove("P18");
    let found = only(&answering(&bare, &article(), &file("CC0")), &by_wikidata());
    assert_eq!((found.biographies.len(), found.portrait), (0, None));
    assert_eq!(found.link.as_deref(), Some("https://www.wikidata.org/wiki/Q36322"));
    assert!(found.born.is_some());
}

#[test]
fn a_page_that_lists_several_people_is_not_a_biography() {
    let mut several = article();
    several["query"]["pages"][0]["pageprops"] = json!({"disambiguation": ""});
    let found = only(&answering(&austen(), &several, &file("CC0")), &by_wikidata());
    assert_eq!(found.biographies.len(), 0);
}

#[test]
fn a_picture_that_isnt_free_or_says_nothing_about_its_terms_is_left_out() {
    let mut closed = file("Fair use");
    closed["query"]["pages"][0]["imageinfo"][0]["extmetadata"]["NonFree"] = json!({"value": "true"});
    let mut silent = file("");
    silent["query"]["pages"][0]["imageinfo"][0]["extmetadata"] = json!({});
    for file in [closed, silent, file(" ")] {
        assert_eq!(
            only(&answering(&austen(), &article(), &file), &by_wikidata()).portrait,
            None
        );
    }
}

#[test]
fn sources_that_disagree_about_a_day_leave_the_year_and_about_a_year_nothing() {
    let born = |claims: Value| {
        let mut entity = austen();
        entity["entities"]["Q36322"]["claims"]["P569"] = claims;
        only(&answering(&entity, &article(), &file("CC0")), &by_wikidata()).born
    };
    let day = |time, precision| claim(&date(time, precision), "normal");
    assert_eq!(
        born(json!([day("1775-12-16", 11), day("1775-12-17", 11)])).as_deref(),
        Some("1775")
    );
    assert_eq!(born(json!([day("1775-12-16", 11), day("1776-12-16", 11)])), None);
    assert_eq!(born(json!([day("1775-12-00", 10)])).as_deref(), Some("1775-12"));
    assert_eq!(born(json!([day("1700-00-00", 7)])), None);
    assert_eq!(born(json!([claim(&date("1775-12-16", 11), "deprecated")])), None);
}
