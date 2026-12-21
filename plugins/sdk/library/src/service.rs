use std::fmt::Write as _;

use base64::Engine as _;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(target_arch = "wasm32")]
use crate::bindings::wordperch::plugin::library_upstream::upstream;
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::upstream;
use crate::{ContentReceipt, CoverImage, Failure};

#[derive(Clone, Debug)]
pub struct Request {
    path: String,
    bearer: bool,
}

#[derive(Deserialize)]
struct Image {
    mime: String,
    data: String,
}

#[derive(Deserialize)]
struct Received {
    size: i64,
    sha256: String,
    declared: Option<i64>,
}

pub fn at(path: impl Into<String>) -> Request {
    Request {
        path: path.into(),
        bearer: false,
    }
}

pub fn encode(text: &str) -> String {
    text.bytes().fold(String::with_capacity(text.len()), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

fn json<T: DeserializeOwned>(answer: &str) -> Result<T, Failure> {
    serde_json::from_str(answer).map_err(|_| Failure::Contract)
}

impl Request {
    #[must_use]
    pub fn bearer(mut self) -> Self {
        self.bearer = true;
        self
    }

    fn send(self, op: &str, body: Option<Value>, book: Option<&str>) -> Result<String, Failure> {
        let mut input = json!({ "path": self.path, "bearer": self.bearer });
        if let Some(fields) = input.as_object_mut() {
            fields.extend(body.map(|body| ("body".to_owned(), body)));
            fields.extend(book.map(|book| ("book".to_owned(), book.into())));
        }
        upstream(op, &input.to_string()).map_err(|code| Failure::of(&code))
    }

    fn send_json<T: DeserializeOwned>(self, op: &str, body: &impl Serialize) -> Result<T, Failure> {
        let body = serde_json::to_value(body).map_err(|_| Failure::Contract)?;
        json(&self.send(op, Some(body), None)?)
    }

    pub fn get<T: DeserializeOwned>(self) -> Result<T, Failure> {
        json(&self.send("get", None, None)?)
    }

    pub fn query<T: DeserializeOwned>(self, body: &impl Serialize) -> Result<T, Failure> {
        self.send_json("lookup", body)
    }

    pub fn post<T: DeserializeOwned>(self, body: &impl Serialize) -> Result<T, Failure> {
        self.send_json("post", body)
    }

    pub fn put<T: DeserializeOwned>(self, body: &impl Serialize) -> Result<T, Failure> {
        self.send_json("put", body)
    }

    pub fn delete<T: DeserializeOwned>(self) -> Result<T, Failure> {
        json(&self.send("delete", None, None)?)
    }

    pub fn image(self) -> Result<CoverImage, Failure> {
        let image: Image = json(&self.send("image", None, None)?)?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(image.data)
            .map_err(|_| Failure::Contract)?;
        Ok(CoverImage {
            type_: image.mime,
            bytes,
        })
    }

    pub fn download(self, book: &str, limit: i64) -> Result<ContentReceipt, Failure> {
        let answer = self.send("download", None, Some(book));
        let received: Received = json(&answer.map_err(Failure::downloading)?)?;
        if received.size > limit {
            return Err(Failure::TooLarge);
        }
        Ok(ContentReceipt {
            bytes: received.size,
            sha256: received.sha256,
            declared_bytes: received.declared,
        })
    }
}
