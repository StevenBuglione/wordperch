use serde_json::Value;

use crate::client::Exchange;
use crate::json::Lookup as _;

pub fn open_backup(exchange: &Exchange) -> Exchange {
    let mut out = exchange.clone();
    if let Some(jobs) = out
        .body
        .as_mut()
        .and_then(|b| b.get_mut("jobs"))
        .and_then(Value::as_array_mut)
    {
        let open =
            |j: &&mut Value| j.at("kind") == "backup" && matches!(j.at("state").as_str(), Some("queued" | "running"));
        for job in jobs.iter_mut().filter(open) {
            for key in ["state", "done", "total", "etaSeconds", "actions", "startedAt"] {
                job[key] = Value::String("<open>".into());
            }
        }
    }
    out
}

pub fn daily_picks(exchange: &Exchange) -> Exchange {
    let mut out = exchange.clone();
    let Some(body) = out.body.as_mut() else {
        return out;
    };
    if let Some(shelves) = body.get_mut("shelves").and_then(Value::as_array_mut) {
        shelves.iter_mut().for_each(daily_shelf);
    }
    for day in ["today", "tomorrow"] {
        if let Some(rows) = body
            .get_mut(day)
            .and_then(|d| d.get_mut("rows"))
            .and_then(Value::as_array_mut)
        {
            for row in rows {
                let length = row.at("sample").as_array().map_or(0, Vec::len);
                row["sample"] = Value::from(length);
            }
        }
    }
    out
}

fn daily_shelf(shelf: &mut Value) {
    match shelf.at("id").as_str() {
        Some("shelf" | "borrowed") => {}
        Some("series") => {
            if let Some(books) = shelf.get_mut("books").and_then(Value::as_array_mut) {
                books.sort_by(|a, b| a.at("title").as_str().cmp(&b.at("title").as_str()));
            }
        }
        _ => shelf["books"] = Value::String("<daily picks>".into()),
    }
}
