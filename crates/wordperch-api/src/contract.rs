//! The operations of the HTTP API and the OpenAPI document assembled from them and their wire types.
//!
//! `cargo xtask contract` writes [`document`] to `contracts/v2/setup.openapi.json` with [`to_text`];
//! the gate checks the file matches, and the Dart client is generated from it.

use std::fmt::Write as _;

use crate::wire::{Object, Registry, Value, Wire, raw};

/// A path and the operations on it.
#[derive(Debug)]
pub struct PathItem {
    pub path: &'static str,
    /// Parameters shared by every operation on the path.
    pub parameters: &'static [Parameter],
    pub operations: &'static [Operation],
}

/// One operation of the API.
#[derive(Debug)]
pub struct Operation {
    pub method: Method,
    pub id: &'static str,
    pub summary: Option<&'static str>,
    pub description: Option<&'static str>,
    /// `security: []`: the operation needs no session.
    pub public: bool,
    pub parameters: &'static [Parameter],
    pub body: Option<Body>,
    pub responses: &'static [Response],
    /// Whether a paired display (TV) may call it, written as `x-wordperch-display`.
    pub display: Display,
}

/// What a paired display (TV) calls instead of an operation. Display routes (`/api/v2/display/...`)
/// are the display's own; for the rest, the clients follow this so a display never reaches a reader's
/// or an administrator's route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    /// Not on a display.
    No,
    /// The display calls the same operation (the server also accepts the display's session there).
    Same,
    /// The display calls this display operation instead.
    Twin(&'static str),
}

/// An HTTP method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    /// The method's name in an OpenAPI path item.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Post => "post",
            Self::Put => "put",
            Self::Patch => "patch",
            Self::Delete => "delete",
        }
    }
}

/// A path, query or header parameter.
#[derive(Debug)]
pub struct Parameter {
    pub name: &'static str,
    pub location: Location,
    /// `None` leaves `required` out (false, except for path parameters, which are always required).
    pub required: Option<bool>,
    pub description: Option<&'static str>,
    pub deprecated: bool,
    pub schema: Schema,
}

/// Where a parameter goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Path,
    Query,
    Header,
}

/// A schema: a wire type's, or JSON for small inline shapes.
#[derive(Clone, Copy)]
pub enum Schema {
    Type(fn(&mut Registry) -> Value),
    Json(&'static str),
}

impl std::fmt::Debug for Schema {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Type(_) => f.write_str("Schema::Type"),
            Self::Json(json) => write!(f, "Schema::Json({json})"),
        }
    }
}

impl Schema {
    /// The schema of `T`.
    #[must_use]
    pub const fn of<T: Wire>() -> Self {
        Self::Type(T::reference)
    }

    fn build(self, registry: &mut Registry) -> Value {
        match self {
            Self::Type(reference) => reference(registry),
            Self::Json(json) => raw(json),
        }
    }
}

/// A request body.
#[derive(Debug)]
pub struct Body {
    pub required: bool,
    pub content: &'static [Media],
}

/// A media type and its schema.
#[derive(Debug)]
pub struct Media {
    pub media_type: &'static str,
    pub schema: Schema,
}

/// A response to an operation.
#[derive(Debug)]
pub struct Response {
    pub status: &'static str,
    pub kind: Reply,
}

/// What a response holds.
#[derive(Debug)]
pub enum Reply {
    /// The shared `{"code": ...}` failure body.
    Error,
    Described {
        description: &'static str,
        content: &'static [Media],
    },
}

/// A WebSocket of the API. OpenAPI can't describe one, so the contract lists them under
/// `x-wordperch-websockets`, by path: the JSON text messages each side sends, as tagged unions, and what its
/// binary frames hold.
#[derive(Debug)]
pub struct WebSocket {
    pub path: &'static str,
    /// A name for the socket, as an operationId names an operation.
    pub id: &'static str,
    pub summary: &'static str,
    /// Which pages may open it: browsers don't apply CORS to a WebSocket.
    pub origin: &'static str,
    /// The text messages the client sends.
    pub client: Schema,
    /// The text messages the server sends.
    pub server: Schema,
    /// What binary frames hold, both ways.
    pub binary: &'static str,
}

/// The contract's title and version.
pub const TITLE: &str = "WordPerch setup and library";
pub const VERSION: &str = "2.0.0";

/// The OpenAPI document for `paths`, with every type they use and the `extra` types the clients need.
#[must_use]
pub fn document(paths: &[&PathItem], sockets: &[&WebSocket], extra: impl FnOnce(&mut Registry)) -> Value {
    let mut registry = Registry::default();
    let mut path_objects = Object::new();
    for item in paths {
        let mut object = Object::new();
        if !item.parameters.is_empty() {
            object.insert("parameters".into(), parameters(item.parameters, &mut registry));
        }
        for operation in item.operations {
            object.insert(
                operation.method.key().into(),
                operation_object(operation, &mut registry),
            );
        }
        path_objects.insert(item.path.into(), Value::Object(object));
    }
    let mut socket_objects = Object::new();
    for socket in sockets {
        socket_objects.insert(
            socket.path.into(),
            serde_json::json!({
                "id": socket.id,
                "summary": socket.summary,
                "origin": socket.origin,
                "client": socket.client.build(&mut registry),
                "server": socket.server.build(&mut registry),
                "binary": socket.binary,
            }),
        );
    }
    extra(&mut registry);
    let mut schemas = Object::new();
    for (name, schema) in registry.schemas() {
        schemas.insert(name.clone(), schema.clone());
    }
    serde_json::json!({
        "openapi": "3.1.0",
        "info": { "title": TITLE, "version": VERSION },
        "paths": path_objects,
        "x-wordperch-websockets": socket_objects,
        "components": {
            "schemas": schemas,
            "responses": {
                "Error": {
                    "description": "Safe failure code",
                    "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } }
                }
            }
        }
    })
}

fn operation_object(operation: &Operation, registry: &mut Registry) -> Value {
    let mut object = Object::new();
    object.insert("operationId".into(), operation.id.into());
    if let Some(summary) = operation.summary {
        object.insert("summary".into(), summary.into());
    }
    if let Some(description) = operation.description {
        object.insert("description".into(), description.into());
    }
    if operation.public {
        object.insert("security".into(), Value::Array(Vec::new()));
    }
    if !operation.parameters.is_empty() {
        object.insert("parameters".into(), parameters(operation.parameters, registry));
    }
    if let Some(body) = &operation.body {
        object.insert(
            "requestBody".into(),
            serde_json::json!({ "required": body.required, "content": content(body.content, registry) }),
        );
    }
    let mut responses = Object::new();
    for response in operation.responses {
        let value = match &response.kind {
            Reply::Error => serde_json::json!({ "$ref": "#/components/responses/Error" }),
            Reply::Described {
                description,
                content: media,
            } => {
                let mut reply = Object::new();
                reply.insert("description".into(), (*description).into());
                if !media.is_empty() {
                    reply.insert("content".into(), content(media, registry));
                }
                Value::Object(reply)
            }
        };
        responses.insert(response.status.into(), value);
    }
    object.insert("responses".into(), Value::Object(responses));
    match operation.display {
        Display::No => {}
        Display::Same => {
            object.insert("x-wordperch-display".into(), "same".into());
        }
        Display::Twin(id) => {
            object.insert("x-wordperch-display".into(), id.into());
        }
    }
    Value::Object(object)
}

fn parameters(list: &[Parameter], registry: &mut Registry) -> Value {
    Value::Array(
        list.iter()
            .map(|parameter| {
                let mut object = Object::new();
                object.insert("name".into(), parameter.name.into());
                let location = match parameter.location {
                    Location::Path => "path",
                    Location::Query => "query",
                    Location::Header => "header",
                };
                object.insert("in".into(), location.into());
                if let Some(required) = parameter.required {
                    object.insert("required".into(), required.into());
                }
                if let Some(description) = parameter.description {
                    object.insert("description".into(), description.into());
                }
                if parameter.deprecated {
                    object.insert("deprecated".into(), true.into());
                }
                object.insert("schema".into(), parameter.schema.build(registry));
                Value::Object(object)
            })
            .collect(),
    )
}

fn content(media: &[Media], registry: &mut Registry) -> Value {
    let mut object = Object::new();
    for item in media {
        object.insert(
            item.media_type.into(),
            serde_json::json!({ "schema": item.schema.build(registry) }),
        );
    }
    Value::Object(object)
}

/// The document as the repository keeps it: two-space indents, with any object or array that fits on
/// its line (up to 120 columns) written on one line, so small schemas stay readable.
#[must_use]
pub fn to_text(document: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, document, 0, 0);
    out.push('\n');
    out
}

const WIDTH: usize = 120;

fn write_value(out: &mut String, value: &Value, indent: usize, used: usize) {
    let compact = compact(value);
    if used + compact.len() <= WIDTH || !matches!(value, Value::Object(_) | Value::Array(_)) || is_empty(value) {
        out.push_str(&compact);
        return;
    }
    let pad = " ".repeat(indent + 2);
    match value {
        Value::Object(object) => {
            out.push_str("{\n");
            for (i, (key, item)) in object.iter().enumerate() {
                let key = compact_string(key);
                let _ = write!(out, "{pad}{key}: ");
                write_value(out, item, indent + 2, indent + 2 + key.len() + 2);
                out.push_str(if i + 1 < object.len() { ",\n" } else { "\n" });
            }
            out.push_str(&" ".repeat(indent));
            out.push('}');
        }
        Value::Array(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                out.push_str(&pad);
                write_value(out, item, indent + 2, indent + 2);
                out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            out.push_str(&" ".repeat(indent));
            out.push(']');
        }
        _ => {}
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

/// One-line JSON with a space after `:` and `,`.
fn compact(value: &Value) -> String {
    match value {
        Value::Object(object) => {
            let items: Vec<String> = object
                .iter()
                .map(|(key, item)| format!("{}: {}", compact_string(key), compact(item)))
                .collect();
            format!("{{{}}}", items.join(", "))
        }
        Value::Array(items) => format!("[{}]", items.iter().map(compact).collect::<Vec<_>>().join(", ")),
        Value::String(text) => compact_string(text),
        other => other.to_string(),
    }
}

fn compact_string(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}
