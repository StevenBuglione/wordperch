use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;

use base64::Engine as _;
use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_plugin::sha256;

use crate::manifest::{self, Manifest};
use crate::{ContentReceipt, Failure, Library};

mod wire;

pub use wire::{Asked, Reply};

const MOST_REQUESTS: usize = 32;
const LARGEST_IMAGE: usize = 2 * 1024 * 1024;
const LARGEST_INPUT: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Answers(u16),
    RefusesDownloads(u16),
    Nonsense,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Permit {
    Read,
    Modify,
    Content(String),
}

struct State {
    manifest: Manifest,
    service: Box<dyn Fn(&Asked) -> Reply>,
    fault: Cell<Option<Fault>>,
    key: RefCell<String>,
    permit: RefCell<Permit>,
    calls: Cell<usize>,
    asked: RefCell<Vec<Asked>>,
    refused: RefCell<Vec<String>>,
    received: RefCell<Vec<u8>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    path: String,
    #[serde(default)]
    body: Option<Value>,
    #[serde(default)]
    bearer: bool,
    #[serde(default)]
    book: Option<String>,
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<State>>> = const { RefCell::new(None) };
}

pub(crate) fn upstream(op: &str, input: &str) -> Result<String, String> {
    let state = CURRENT.with(|current| current.borrow().clone());
    let Some(state) = state else {
        fail("service requests work only in a component or inside a LibraryHost call".to_owned());
    };
    state.answer(op, input).map_err(|failure| failure.code().to_owned())
}

#[expect(clippy::panic, reason = "a test host reports a wrong test the way an assertion does")]
pub(crate) fn fail(message: String) -> ! {
    std::panic::panic_any(message)
}

fn status(status: u16) -> Result<(), Failure> {
    match status {
        200..=299 => Ok(()),
        300..=399 => Err(Failure::RedirectDenied),
        401 => Err(Failure::KeyRejected),
        403 => Err(Failure::AccessDenied),
        404 => Err(Failure::NotFound),
        408 | 429 | 500..=599 => Err(Failure::Unavailable),
        _ => Err(Failure::Contract),
    }
}

fn unsafe_path(path: &str) -> bool {
    let route = path.split('?').next().unwrap_or_default().to_ascii_lowercase();
    path.len() > 4096
        || path.starts_with('/')
        || path.contains(['\\', '#'])
        || path.chars().any(char::is_control)
        || ["%2e", "%2f", "%5c", "%25"].iter().any(|code| route.contains(code))
        || path.split('/').any(|part| matches!(part, "." | ".."))
        || path.split('/').next().is_some_and(|part| part.contains(':'))
}

impl State {
    fn refuse<T>(&self, why: String) -> Result<T, Failure> {
        self.refused.borrow_mut().push(why);
        Err(Failure::AccessDenied)
    }

    fn method(&self, op: &str, input: &Input) -> Result<&'static str, Failure> {
        let route = input.path.split('?').next().unwrap_or_default();
        let writes = *self.permit.borrow() == Permit::Modify;
        let writable = self.manifest.asks("library:write");
        match op {
            "get" | "image" => Ok("GET"),
            "download" => match &*self.permit.borrow() {
                Permit::Content(book) if input.book.as_ref() == Some(book) => Ok("GET"),
                Permit::Content(_) | Permit::Read | Permit::Modify => self.refuse(format!(
                    "The server refused to download {route}. Only content() may download, and only the book it was asked for."
                )),
            },
            "lookup" if self.manifest.reads.iter().any(|read| read == route) => Ok("POST"),
            "lookup" => self.refuse(format!(
                "The server refused to query {route}. List \"{route}\" under \"reads\" in plugin.json."
            )),
            "post" | "put" | "delete" if writes && writable => Ok(match op {
                "post" => "POST",
                "put" => "PUT",
                _ => "DELETE",
            }),
            "post" | "put" | "delete" if !writable => self.refuse(format!(
                "The server refused to change {route}. Add \"library:write\" to the permissions in plugin.json."
            )),
            _ => self.refuse(format!(
                "The server refused {op} {route}. Only a method that changes something may send it."
            )),
        }
    }

    fn answer(&self, op: &str, input: &str) -> Result<String, Failure> {
        if self.calls.get() >= MOST_REQUESTS || input.len() > LARGEST_INPUT {
            self.refused.borrow_mut().push(format!(
                "The server stopped a call that made more than {MOST_REQUESTS} requests or sent more than 128 KiB."
            ));
            return Err(Failure::Contract);
        }
        self.calls.set(self.calls.get() + 1);
        let input: Input = serde_json::from_str(input).map_err(|_| Failure::Contract)?;
        let method = self.method(op, &input)?;
        if unsafe_path(&input.path) {
            return self.refuse(format!(
                "The server refused the path '{}'. Write it relative to the owner's address, without .. in it. An id with a slash, a backslash or a percent sign can only go after the question mark.",
                input.path
            ));
        }
        let asked = Asked::new(&self.key.borrow(), method, &input.path, input.body, input.bearer);
        self.asked.borrow_mut().push(asked.clone());
        let reply = match self.fault.get() {
            Some(Fault::Answers(status)) => Reply::status(status),
            Some(Fault::RefusesDownloads(status)) if op == "download" => Reply::status(status),
            Some(Fault::Nonsense) => Reply::json(&json!({})),
            Some(Fault::RefusesDownloads(_)) | None => (self.service)(&asked),
        };
        status(reply.status)?;
        self.decode(op, reply)
    }

    fn decode(&self, op: &str, reply: Reply) -> Result<String, Failure> {
        match op {
            "download" => {
                if reply.bytes.is_empty() {
                    return Err(Failure::Incomplete);
                }
                let receipt = json!({
                    "size": reply.bytes.len(), "sha256": sha256::hex(&reply.bytes), "declared": reply.bytes.len(),
                });
                *self.received.borrow_mut() = reply.bytes;
                Ok(receipt.to_string())
            }
            "image" => {
                let shown = matches!(
                    reply.content_type.as_str(),
                    "image/png" | "image/jpeg" | "image/webp" | "image/gif"
                );
                if !shown || reply.bytes.is_empty() || reply.bytes.len() > LARGEST_IMAGE {
                    return Err(Failure::NotFound);
                }
                let data = base64::engine::general_purpose::STANDARD.encode(&reply.bytes);
                Ok(json!({ "mime": reply.content_type, "data": data }).to_string())
            }
            _ if reply.bytes.is_empty() => Ok("null".to_owned()),
            _ => {
                let answer: Value = serde_json::from_slice(&reply.bytes).map_err(|_| Failure::Contract)?;
                Ok(answer.to_string())
            }
        }
    }
}

pub struct LibraryHost<L> {
    state: Rc<State>,
    library: PhantomData<fn() -> L>,
}

impl<L> std::fmt::Debug for LibraryHost<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryHost").finish_non_exhaustive()
    }
}

struct Restore(Option<Rc<State>>);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.with(|current| *current.borrow_mut() = self.0.take());
    }
}

impl<L: Library + Default> LibraryHost<L> {
    pub fn new(plugin_json: &str, service: impl Fn(&Asked) -> Reply + 'static) -> Self {
        let (manifest, report) = manifest::check(plugin_json);
        let Some(manifest) = manifest.filter(|_| report.ok()) else {
            fail(format!(
                "the server would refuse plugin.json: {}",
                report.problems.join("; ")
            ));
        };
        let state = State {
            manifest,
            service: Box::new(service),
            fault: Cell::new(None),
            key: RefCell::default(),
            permit: RefCell::new(Permit::Read),
            calls: Cell::new(0),
            asked: RefCell::default(),
            refused: RefCell::default(),
            received: RefCell::default(),
        };
        Self {
            state: Rc::new(state),
            library: PhantomData,
        }
    }

    pub fn set_fault(&self, fault: Option<Fault>) {
        self.state.fault.set(fault);
    }

    pub fn manifest(&self) -> &Manifest {
        &self.state.manifest
    }

    fn call<R>(&self, key: &str, permit: Permit, body: impl FnOnce(&L) -> R) -> R {
        key.clone_into(&mut self.state.key.borrow_mut());
        *self.state.permit.borrow_mut() = permit;
        self.state.calls.set(0);
        let previous = CURRENT.with(|current| current.borrow_mut().replace(Rc::clone(&self.state)));
        let _restore = Restore(previous);
        body(&L::default())
    }

    pub fn read<R>(&self, key: &str, body: impl FnOnce(&L) -> R) -> R {
        self.call(key, Permit::Read, body)
    }

    pub fn change<R>(&self, key: &str, body: impl FnOnce(&L) -> R) -> R {
        self.call(key, Permit::Modify, body)
    }

    pub fn content(&self, key: &str, book: &str, limit: i64) -> Result<(ContentReceipt, Vec<u8>), Failure> {
        self.state.received.borrow_mut().clear();
        let receipt = self.call(key, Permit::Content(book.to_owned()), |library| {
            library.content(book, limit)
        })?;
        let received = self.state.received.take();
        if received.is_empty() {
            return Err(Failure::Incomplete);
        }
        Ok((receipt, received))
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.state.asked.borrow().clone()
    }

    pub fn refused(&self) -> Vec<String> {
        self.state.refused.borrow().clone()
    }
}
