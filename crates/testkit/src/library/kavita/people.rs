use serde_json::{Value, json};

use super::{Answer, Request, data, status};
use crate::library::data::Series;

fn writers(visible: &[Series]) -> Vec<data::Person> {
    let mut people: Vec<data::Person> = Vec::new();
    for series in visible {
        if !people.contains(&series.author) {
            people.push(series.author);
        }
    }
    people
}

pub(super) fn listed(visible: &[Series]) -> Answer {
    let people = writers(visible).into_iter().map(|p| {
        json!({
            "id": p.id, "name": p.name, "description": p.biography,
            "coverImage": p.portrait.then(|| format!("person{}.png", p.id)),
        })
    });
    super::json(&Value::from(people.collect::<Vec<_>>()))
}

pub(super) fn picture(request: &Request, visible: &[Series]) -> Answer {
    let asked = request.text("personId");
    writers(visible)
        .into_iter()
        .find(|p| Some(p.id.to_string().as_str()) == asked)
        .and_then(|p| p.picture())
        .map_or(status(404), |bytes| (200, "image/png", bytes, None))
}
