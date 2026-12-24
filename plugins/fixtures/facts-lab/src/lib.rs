use wordperch_plugin::facts::{
    Book, BookIdentifier, Contributor, Credit, CreditedText, Fact, FactValue, Facts, Identifier, KnownWork, Level,
    Person, PersonLookup, Picture, Question, Reply, Request, SeriesPlace, Step, encoded,
};
use wordperch_plugin::{Contributions, Plugin, settings};

#[derive(Default)]
struct FactsLab;

impl Plugin for FactsLab {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

fn credit(licence: &str) -> Credit {
    Credit {
        link: Some("http://lab.example/page".to_owned()),
        licence: Some(licence.to_owned()),
        licence_link: None,
        creator: Some("<a href=\"https://lab.example\">A painter</a>".to_owned()),
    }
}

fn picture(address: &str) -> Picture {
    Picture {
        address: format!("{address}/picture"),
        width: Some(1200),
        height: Some(1600),
        credit: credit("CC BY-SA 4.0"),
    }
}

fn person(address: &str, name: &str, asked: Option<&PersonLookup>) -> Person {
    let key = settings::get("token").map_or_else(|| "no key seen".to_owned(), |key| format!("saw {key}"));
    let mut person = Person::new("P1", name);
    person.identifiers.push(Identifier::new("lab", "P1"));
    person.works.push(KnownWork {
        title: "A Synthetic Book".to_owned(),
        identifiers: vec![Identifier::new("isbn", "9780306406157")],
    });
    person.born = Some("1901-02-03".to_owned());
    person.sort_name = Some("Not listed in the manifest".to_owned());
    let languages = asked.map_or_else(
        || vec!["en".to_owned()],
        |asked| asked.languages.iter().chain(&asked.otherwise).cloned().collect(),
    );
    for language in languages {
        person.biographies.push(CreditedText {
            text: format!("<p>{name} <b>wrote</b>.</p><script>x</script>{key}"),
            language: Some(language),
            credit: credit("CC0"),
        });
    }
    person.portrait = Some(picture(address));
    person
}

fn book(address: &str, title: &str) -> Book {
    let mut book = Book::new("B1", title);
    book.identifiers
        .push(BookIdentifier::new("isbn", "9780306406157", Level::Edition));
    book.identifiers
        .push(BookIdentifier::new("lab-work", "W1", Level::Work));
    book.authors.push(Contributor {
        name: "Ann Reed".to_owned(),
        role: None,
        identifiers: vec![Identifier::new("lab", "P1")],
    });
    book.series.push(SeriesPlace {
        name: "Synthetic Books".to_owned(),
        number: Some("1.5".to_owned()),
        identifiers: Vec::new(),
    });
    book.description = Some(CreditedText {
        text: "One.\n\nTwo.".to_owned(),
        language: None,
        credit: credit("CC0"),
    });
    book.published = Some("2001-05".to_owned());
    book.language = Some("en".to_owned());
    book.publisher = Some("Not listed in the manifest".to_owned());
    book.covers.push(picture(address));
    book.facts.push(Fact {
        label: "Pages read aloud".to_owned(),
        values: vec![FactValue::Number(12.0)],
    });
    book
}

fn address() -> String {
    settings::get("address").unwrap_or_default()
}

impl Facts for FactsLab {
    fn begin(&self, question: &Question) -> Step {
        let path = match question {
            Question::ReadPerson(one) => format!("people/{}", encoded(&one.identifier.value)),
            Question::ReadBook(one) => format!("books/{}", encoded(&one.value)),
            Question::FindPeople(query) => format!("find/people/{}", encoded(&query.names.concat())),
            Question::FindBooks(query) => format!("find/books/{}", encoded(&query.title)),
        };
        Request::get(format!("{}/{path}", address())).note("first")
    }

    fn next(&self, question: &Question, _: &str, reply: &Reply) -> Step {
        if let Some(step) = reply.refusal() {
            return step;
        }
        if let Some(next) = reply.body.strip_prefix("next ") {
            return Request::get(next).note("next");
        }
        match question {
            Question::ReadPerson(asked) => Step::People(vec![person(&address(), &reply.body, Some(asked))]),
            Question::FindPeople(_) => Step::People(vec![person(&address(), &reply.body, None)]),
            Question::ReadBook(_) | Question::FindBooks(_) => Step::Books(vec![book(&address(), &reply.body)]),
        }
    }
}

wordperch_plugin::export!(FactsLab, facts);
