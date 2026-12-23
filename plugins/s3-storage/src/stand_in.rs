use std::collections::BTreeMap;

use wordperch_plugin::backup_storage::{Answer, Method, Request};
use wordperch_plugin::test_host::StandIn;

use crate::xml;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    S3,
    FailsAtTheEnd,
    Another,
}

#[derive(Default)]
pub(crate) struct Bucket {
    kind: Kind,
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

fn missing(code: &str) -> Answer {
    Answer {
        code: Some(code.to_owned()),
        ..status(404)
    }
}

fn said(body: &str) -> Answer {
    Answer {
        body: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}").into_bytes(),
        ..status(200)
    }
}

fn asked<'a>(request: &'a Request, wanted: &str) -> Option<&'a str> {
    let found = request.query.iter().find(|(name, _)| name == wanted);
    found.map(|(_, value)| value.as_str())
}

impl Bucket {
    pub(crate) fn failing_at_the_end() -> Self {
        Self {
            kind: Kind::FailsAtTheEnd,
            ..Self::default()
        }
    }

    pub(crate) fn another_kind_of_server() -> Self {
        Self {
            kind: Kind::Another,
            ..Self::default()
        }
    }

    fn open(&self, prefix: &str) -> Answer {
        let open: Vec<String> = self
            .uploads
            .iter()
            .filter(|(_, (name, _))| name.starts_with(prefix))
            .map(|(id, (name, _))| format!("<Upload><Key>{name}</Key><UploadId>{id}</UploadId></Upload>"))
            .collect();
        let open = open.concat();
        said(&format!(
            "<ListMultipartUploadsResult xmlns=\"x\"><IsTruncated>false</IsTruncated>{open}</ListMultipartUploadsResult>"
        ))
    }

    fn list(&self, request: &Request) -> Answer {
        let prefix = asked(request, "prefix").unwrap_or_default();
        if asked(request, "uploads").is_some() {
            return self.open(prefix);
        }
        if asked(request, "list-type") != Some("2") {
            return status(400);
        }
        let after = asked(request, "continuation-token").and_then(|token| token.strip_prefix("more&"));
        let limit = asked(request, "max-keys")
            .and_then(|text| text.parse().ok())
            .unwrap_or(1000);
        let found: Vec<(&String, &Vec<u8>)> = self
            .files
            .iter()
            .filter(|(name, _)| name.starts_with(prefix) && name.as_str() > after.unwrap_or_default())
            .collect();
        let entries: Vec<String> = found
            .iter()
            .take(limit)
            .map(|(name, bytes)| {
                let size = bytes.len();
                format!(
                    "<Contents><Key>{name}</Key><LastModified>2026-12-23T10:11:12.000Z</LastModified><Size>{size}</Size></Contents>"
                )
            })
            .collect();
        let more = found.len() > limit;
        let last = found.iter().take(limit).next_back().map(|(name, _)| name.as_str());
        let next = last.filter(|_| more).map_or_else(String::new, |name| {
            format!("<NextContinuationToken>more&amp;{name}</NextContinuationToken>")
        });
        let entries = entries.concat();
        said(&format!(
            "<ListBucketResult xmlns=\"x\"><IsTruncated>{more}</IsTruncated>{next}{entries}</ListBucketResult>"
        ))
    }

    fn read(&self, request: &Request) -> Answer {
        let Some(bytes) = self.files.get(&request.name) else {
            return missing("NoSuchKey");
        };
        let Some((offset, length)) = request.range else {
            return Answer {
                body: bytes.clone(),
                ..status(200)
            };
        };
        let part = bytes.iter().skip(usize::try_from(offset).unwrap_or(usize::MAX));
        Answer {
            body: part
                .take(usize::try_from(length).unwrap_or(usize::MAX))
                .copied()
                .collect(),
            ..status(206)
        }
    }

    fn finish(&mut self, id: &str, body: &[u8]) -> Answer {
        if self.kind == Kind::FailsAtTheEnd {
            return said("<Error><Code>InternalError</Code><Message>Try again.</Message></Error>");
        }
        let Some((name, parts)) = self.uploads.remove(id) else {
            return missing("NoSuchUpload");
        };
        let list = String::from_utf8_lossy(body);
        let mut whole = Vec::new();
        for part in xml::every(&list, "Part") {
            let number = xml::text(part, "PartNumber").unwrap_or_default();
            let bytes = parts.get(&number).cloned().unwrap_or_default();
            if xml::text(part, "ETag") != Some(tag(&bytes)) {
                return missing("InvalidPart");
            }
            whole.extend(bytes);
        }
        self.files.insert(name, whole);
        said("<CompleteMultipartUploadResult xmlns=\"x\"><ETag>&quot;1&quot;</ETag></CompleteMultipartUploadResult>")
    }

    fn write(&mut self, request: &Request, body: &[u8]) -> Answer {
        if let Some(id) = asked(request, "uploadId") {
            let Some((_, parts)) = self.uploads.get_mut(id) else {
                return missing("NoSuchUpload");
            };
            let number = asked(request, "partNumber").unwrap_or_default();
            parts.insert(number.to_owned(), body.to_vec());
        } else {
            self.files.insert(request.name.clone(), body.to_vec());
        }
        Answer {
            tag: Some(tag(body)),
            ..status(200)
        }
    }

    fn begin(&mut self, request: &Request) -> Answer {
        self.begun += 1;
        let id = format!("upload+{}/=", self.begun);
        let answer = said(&format!(
            "<InitiateMultipartUploadResult><UploadId>{id}</UploadId></InitiateMultipartUploadResult>"
        ));
        self.uploads.insert(id, (request.name.clone(), BTreeMap::new()));
        answer
    }
}

fn tag(bytes: &[u8]) -> String {
    let sum = bytes
        .iter()
        .fold(7_u64, |sum, byte| sum.wrapping_mul(31).wrapping_add(u64::from(*byte)));
    format!("\"{sum:x}\"")
}

impl StandIn for Bucket {
    fn answer(&mut self, request: &Request, body: &[u8]) -> Answer {
        if self.kind == Kind::Another {
            return said("<html><body>Welcome</body></html>");
        }
        match (request.method, asked(request, "uploadId")) {
            (Method::Get | Method::Head, _) if request.name.is_empty() => self.list(request),
            (Method::Get | Method::Head, _) => self.read(request),
            (Method::Put, _) => self.write(request, body),
            (Method::Post, Some(id)) => self.finish(id, body),
            (Method::Post, None) => self.begin(request),
            (Method::Delete, Some(id)) if self.uploads.remove(id).is_none() => missing("NoSuchUpload"),
            (Method::Delete, Some(_)) => status(204),
            (Method::Delete, None) => {
                self.files.remove(&request.name);
                status(204)
            }
        }
    }
}
