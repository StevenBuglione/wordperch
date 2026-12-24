mod books;
mod people;
#[cfg(test)]
mod tests;

use wordperch_plugin::facts::{Facts, Question, Reply, Request, Step, encoded};
use wordperch_plugin::{Contributions, Plugin};

const CATALOGUE: &str = "https://catalogue.example.org";
const AUTHOR: &str = "hello-author";

#[derive(Default)]
struct HelloFacts;

impl Plugin for HelloFacts {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

impl Facts for HelloFacts {
    fn begin(&self, question: &Question) -> Step {
        match question {
            Question::ReadPerson(author) => {
                Request::get(format!("{CATALOGUE}/authors/{}", encoded(&author.identifier.value))).note("author")
            }
            Question::FindPeople(query) => match query.names.first() {
                Some(name) => Request::get(format!("{CATALOGUE}/authors?q={}", encoded(name))).note("authors"),
                None => Step::Nothing,
            },
            Question::ReadBook(isbn) => {
                Request::get(format!("{CATALOGUE}/isbn/{}", encoded(&isbn.value))).note("edition")
            }
            Question::FindBooks(_) => Step::Nothing,
        }
    }

    fn next(&self, _question: &Question, note: &str, reply: &Reply) -> Step {
        if let Some(step) = reply.refusal() {
            return step;
        }
        match note {
            "author" => people::one(&reply.body),
            "authors" => people::several(&reply.body),
            "edition" => books::edition(&reply.body),
            edition => books::work(edition, &reply.body),
        }
    }
}

fn unreadable(error: &serde_json::Error) -> Step {
    Step::Failed(format!("the catalogue's answer could not be read: {error}"))
}

wordperch_plugin::export!(HelloFacts, facts);
