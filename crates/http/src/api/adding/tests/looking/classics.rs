use super::*;

struct Work {
    id: &'static str,
    title: &'static str,
    subtitle: Option<&'static str>,
    author: &'static str,
    year: i32,
    isbn: &'static str,
}

const fn work(
    id: &'static str,
    (title, subtitle): (&'static str, Option<&'static str>),
    author: &'static str,
    year: i32,
    isbn: &'static str,
) -> Work {
    Work {
        id,
        title,
        subtitle,
        author,
        year,
        isbn,
    }
}

const WORKS: [Work; 9] = [
    work(
        "pride",
        ("Pride and Prejudice", None),
        "Jane Austen",
        1813,
        "9780141439518",
    ),
    work("emma", ("Emma", None), "Jane Austen", 1815, "9780141439587"),
    work("persuasion", ("Persuasion", None), "Jane Austen", 1817, "9780141439686"),
    work(
        "frankenstein",
        ("Frankenstein", Some("Or, The Modern Prometheus")),
        "Mary Shelley",
        1818,
        "9780141439471",
    ),
    work("dracula", ("Dracula", None), "Bram Stoker", 1897, "9780141439846"),
    work(
        "alice",
        ("Alice's Adventures in Wonderland", None),
        "Lewis Carroll",
        1865,
        "9780141439761",
    ),
    work(
        "moby",
        ("Moby-Dick", Some("Or, The Whale")),
        "Herman Melville",
        1851,
        "9780142437247",
    ),
    work(
        "augustine",
        ("Confessions", None),
        "Augustine of Hippo",
        400,
        "9780140441147",
    ),
    work(
        "rousseau",
        ("Confessions", None),
        "Jean-Jacques Rousseau",
        1782,
        "9780140440331",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Says {
    Right,
    Asks(&'static [&'static str]),
    NotFound,
}

struct File {
    name: &'static str,
    title: Option<&'static str>,
    author: Option<&'static str>,
    isbn: Option<&'static str>,
    text: &'static str,
    is: &'static str,
    says: Says,
}

const FILES: [File; 14] = [
    File {
        name: "good.epub",
        title: Some("Pride and Prejudice"),
        author: Some("Jane Austen"),
        isbn: Some("9780141439518"),
        text: "It is a truth universally acknowledged.",
        is: "pride",
        says: Says::Right,
    },
    File {
        name: "no number.epub",
        title: Some("Emma"),
        author: Some("Jane Austen"),
        isbn: None,
        text: "Emma Woodhouse, handsome, clever, and rich.",
        is: "emma",
        says: Says::Right,
    },
    File {
        name: "author reversed.epub",
        title: Some("Dracula"),
        author: Some("Stoker, Bram"),
        isbn: None,
        text: "3 May. Bistritz. Left Munich at 8:35 P.M.",
        is: "dracula",
        says: Says::Right,
    },
    File {
        name: "number of another book by the same author.epub",
        title: Some("Persuasion"),
        author: Some("Jane Austen"),
        isbn: Some("9780141439587"),
        text: "Sir Walter Elliot, of Kellynch Hall.",
        is: "persuasion",
        says: Says::Right,
    },
    File {
        name: "number of a stranger's book.epub",
        title: Some("Alice's Adventures in Wonderland"),
        author: Some("Lewis Carroll"),
        isbn: Some("9780141439846"),
        text: "Alice was beginning to get very tired.",
        is: "alice",
        says: Says::Right,
    },
    File {
        name: "number of a book with the same title.epub",
        title: Some("Confessions"),
        author: Some("Augustine of Hippo"),
        isbn: Some("9780140440331"),
        text: "Great art Thou, O Lord, and greatly to be praised.",
        is: "augustine",
        says: Says::Right,
    },
    File {
        name: "number and a wrong author.epub",
        title: Some("Dracula"),
        author: Some("Mary Shelley"),
        isbn: Some("9780141439846"),
        text: "3 May. Bistritz. Left Munich at 8:35 P.M.",
        is: "dracula",
        says: Says::Asks(&["dracula"]),
    },
    File {
        name: "title misspelt.epub",
        title: Some("Frankenstien"),
        author: Some("Mary Shelley"),
        isbn: None,
        text: "You will rejoice to hear that no disaster.",
        is: "frankenstein",
        says: Says::Asks(&["frankenstein"]),
    },
    File {
        name: "no author.epub",
        title: Some("Moby-Dick"),
        author: None,
        isbn: None,
        text: "Call me Ishmael.",
        is: "moby",
        says: Says::Asks(&["moby"]),
    },
    File {
        name: "no author and two such books.epub",
        title: Some("Confessions"),
        author: None,
        isbn: None,
        text: "I have entered upon a performance.",
        is: "rousseau",
        says: Says::Asks(&["augustine", "rousseau"]),
    },
    File {
        name: "pg84.epub",
        title: None,
        author: None,
        isbn: Some("9780141439471"),
        text: "You will rejoice to hear that no disaster.",
        is: "frankenstein",
        says: Says::Right,
    },
    File {
        name: "Emma.epub",
        title: None,
        author: None,
        isbn: None,
        text: "Emma Woodhouse, handsome, clever, and rich.",
        is: "emma",
        says: Says::Asks(&["emma"]),
    },
    File {
        name: "wrong author.epub",
        title: Some("Moby-Dick"),
        author: Some("Jane Austen"),
        isbn: None,
        text: "Call me Ishmael.",
        is: "moby",
        says: Says::NotFound,
    },
    File {
        name: "scan_0017.epub",
        title: None,
        author: None,
        isbn: None,
        text: "Call me Ishmael.",
        is: "moby",
        says: Says::NotFound,
    },
];

fn known(work: &Work) -> BookRecord {
    let mut known = record(work.id, work.title, work.author);
    known.subtitle = work.subtitle.map(str::to_owned);
    known.first_published = Some(work.year);
    known.identifiers.push(BookIdentifier {
        kind: "isbn".to_owned(),
        value: work.isbn.to_owned(),
        level: Level::Edition,
    });
    known
}

impl File {
    fn bytes(&self) -> Vec<u8> {
        let tag = |tag: &str, text: Option<&str>| {
            text.map_or_else(String::new, |text| format!("<dc:{tag}>{text}</dc:{tag}>"))
        };
        let isbn = self.isbn.map(|isbn| format!("urn:isbn:{isbn}"));
        let metadata = [
            tag("title", self.title),
            tag("creator", self.author),
            tag("identifier", isbn.as_deref()),
        ];
        book::epub(&metadata.concat(), &format!("{} ", self.text).repeat(40))
    }
}

impl Home {
    async fn told(&self, item: &Value) -> (Value, Value) {
        let mut now = self.now(&self.bea, item).await;
        if let Some(question) = now["question"].as_object_mut() {
            question.remove("id");
        }
        (now, self.details(&self.bea, item).await)
    }
}

fn judge(file: &File, (now, details): &(Value, Value)) {
    let truth = WORKS.iter().find(|work| work.id == file.is).unwrap();
    let value = |name: &str| field(details, name)["value"].clone();
    let found = value("firstPublished");
    let at = file.name;
    match file.says {
        Says::Right => {
            assert_eq!(now["lookup"], lookup("certain", false), "{at}: {now}");
            assert_eq!(now["question"], Value::Null, "{at}");
            assert_eq!((value("title"), found), (json!(truth.title), json!(truth.year)), "{at}");
            assert_eq!(value("authors"), json!([truth.author]), "{at}");
        }
        Says::Asks(which) => {
            assert_eq!(now["lookup"]["identity"], "asking", "{at}: {now}");
            assert_eq!(found, Value::Null, "{at} takes nothing before the answer");
            let offered = now["question"]["candidates"].as_array().unwrap();
            let offered: Vec<_> = offered.iter().map(|one| (&one["name"], &one["authors"][0])).collect();
            let expected: Vec<_> = which
                .iter()
                .map(|id| WORKS.iter().find(|work| work.id == *id).unwrap())
                .map(|work| {
                    let subtitle = work.subtitle.map_or_else(String::new, |more| format!(": {more}"));
                    (json!(format!("{}{subtitle}", work.title)), json!(work.author))
                })
                .collect();
            let expected: Vec<_> = expected.iter().map(|(name, author)| (name, author)).collect();
            assert_eq!(offered, expected, "{at}");
            assert!(which.contains(&file.is), "{at} offers the right book");
        }
        Says::NotFound => {
            assert_eq!(now["lookup"]["identity"], "unknown", "{at}: {now}");
            assert_eq!((&now["question"], found), (&Value::Null, Value::Null), "{at}");
        }
    }
}

fn source_with(works: impl Iterator<Item = &'static Work>) -> Arc<Shelf> {
    shelf("shelf", &["isbn"], true, works.map(known).collect())
}

async fn alone(file: &File, source: &Arc<Shelf>) -> (Home, Value) {
    let home = Home::new().await;
    home.turns_on(&[source]).await;
    let item = home.add(&home.bea, file.name, &file.bytes()).await;
    home.looks().await;
    (home, item)
}

#[tokio::test]
async fn public_domain_books_with_good_wrong_and_missing_details_are_right_or_asked_about() {
    let source = source_with(WORKS.iter());
    for file in &FILES {
        let (home, item) = alone(file, &source).await;
        let first = home.told(&item).await;
        judge(file, &first);

        let path = format!("{PATH}/{}/lookup", text(&item, "id"));
        let again = home.ask(&home.bea, "POST", &path, Value::Null).await;
        assert_eq!(again.status, 200, "{}", again.body);
        home.looks().await;
        assert_eq!(home.told(&item).await, first, "{} a second time", file.name);
    }
}

#[tokio::test]
async fn a_source_that_answers_in_another_order_ends_with_the_same_books_and_questions() {
    let source = source_with(WORKS.iter().rev());
    for file in &FILES {
        let (home, item) = alone(file, &source).await;
        judge(file, &home.told(&item).await);
    }
}
