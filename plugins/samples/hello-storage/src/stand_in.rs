use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordperch_plugin::backup_storage::{Answer, Method, Request};
use wordperch_plugin::test_host::StandIn;

#[derive(Default)]
pub(crate) struct FileServer {
    files: BTreeMap<String, Vec<u8>>,
    uploads: BTreeMap<String, (String, BTreeMap<String, Vec<u8>>)>,
    begun: u32,
}

fn status(status: u16) -> Answer {
    Answer {
        status,
        tag: None,
        code: None,
        retry_after: None,
        body: Vec::new(),
    }
}

fn said(body: Vec<u8>) -> Answer {
    Answer { body, ..status(200) }
}

fn told(body: &Value) -> Answer {
    said(body.to_string().into_bytes())
}

fn asked<'a>(request: &'a Request, wanted: &str) -> Option<&'a str> {
    let found = request.query.iter().find(|(name, _)| name == wanted);
    found.map(|(_, value)| value.as_str())
}

impl FileServer {
    fn list(&self, request: &Request) -> Answer {
        let prefix = asked(request, "prefix").unwrap_or_default();
        if asked(request, "uploads").is_some() {
            let open = self.uploads.iter().filter(|(_, (name, _))| name.starts_with(prefix));
            let open: Vec<Value> = open
                .map(|(id, (name, _))| json!({"name": name, "upload": id}))
                .collect();
            return told(&json!({ "uploads": open }));
        }
        let after = asked(request, "after").unwrap_or_default();
        let limit = asked(request, "limit")
            .and_then(|text| text.parse().ok())
            .unwrap_or(100);
        let found: Vec<(&String, &Vec<u8>)> = self
            .files
            .iter()
            .filter(|(name, _)| name.starts_with(prefix) && name.as_str() > after)
            .collect();
        let page: Vec<Value> = found
            .iter()
            .take(limit)
            .map(|(name, bytes)| json!({"name": name, "size": bytes.len(), "changed": 1_700_000_000}))
            .collect();
        let next = (found.len() > limit).then(|| page.last().map(|last| last["name"].clone()));
        told(&json!({ "files": page, "next": next.flatten() }))
    }

    fn read(&self, request: &Request) -> Answer {
        let Some(bytes) = self.files.get(&request.name) else {
            return status(404);
        };
        let (offset, length) = request.range.unwrap_or((0, u64::MAX));
        let part = bytes.iter().skip(usize::try_from(offset).unwrap_or(usize::MAX));
        said(
            part.take(usize::try_from(length).unwrap_or(usize::MAX))
                .copied()
                .collect(),
        )
    }

    fn finish(&mut self, id: &str, body: &[u8]) -> Answer {
        let Some((name, parts)) = self.uploads.remove(id) else {
            return status(404);
        };
        let numbers: Vec<String> = serde_json::from_slice(body).unwrap_or_default();
        let whole = numbers.iter().filter_map(|number| parts.get(number)).flatten().copied();
        self.files.insert(name, whole.collect());
        status(200)
    }
}

impl StandIn for FileServer {
    fn answer(&mut self, request: &Request, body: &[u8]) -> Answer {
        let upload = asked(request, "upload");
        match (request.method, upload) {
            (Method::Get | Method::Head, _) if request.name.is_empty() => self.list(request),
            (Method::Get | Method::Head, _) => self.read(request),
            (Method::Put, None) => {
                self.files.insert(request.name.clone(), body.to_vec());
                status(201)
            }
            (Method::Put, Some(id)) => match self.uploads.get_mut(id) {
                Some((_, parts)) => {
                    parts.insert(asked(request, "part").unwrap_or_default().to_owned(), body.to_vec());
                    status(201)
                }
                None => status(404),
            },
            (Method::Post, Some(id)) => self.finish(id, body),
            (Method::Post, None) => {
                self.begun += 1;
                let id = format!("upload-{}", self.begun);
                self.uploads.insert(id.clone(), (request.name.clone(), BTreeMap::new()));
                told(&json!({ "upload": id }))
            }
            (Method::Delete, Some(id)) => status(if self.uploads.remove(id).is_some() { 204 } else { 404 }),
            (Method::Delete, None) => status(if self.files.remove(&request.name).is_some() {
                204
            } else {
                404
            }),
        }
    }
}
