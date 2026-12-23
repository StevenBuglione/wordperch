use std::fmt::Write as _;

use wordperch_core::permission::{Permission, Scope};

use crate::wire::{Object, Registry, Value, Wire, raw};

#[derive(Debug)]
pub struct PathItem {
    pub path: &'static str,
    pub parameters: &'static [Parameter],
    pub operations: &'static [Operation],
}

#[derive(Debug)]
pub struct Operation {
    pub method: Method,
    pub id: &'static str,
    pub summary: Option<&'static str>,
    pub description: Option<&'static str>,
    pub needs: Needs,
    pub parameters: &'static [Parameter],
    pub body: Option<Body>,
    pub responses: &'static [Response],
    pub display: Display,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Nobody(&'static str),
    Permission(Permission),
    Scoped(Permission, Scope),
    Ticketed(Permission, Option<Scope>),
}

impl Needs {
    #[must_use]
    pub const fn permission(self) -> Option<Permission> {
        match self {
            Self::Nobody(_) => None,
            Self::Permission(permission) | Self::Scoped(permission, _) | Self::Ticketed(permission, _) => {
                Some(permission)
            }
        }
    }

    #[must_use]
    pub const fn scope(self) -> Option<Scope> {
        match self {
            Self::Nobody(_) | Self::Permission(_) => None,
            Self::Scoped(_, scope) => Some(scope),
            Self::Ticketed(_, scope) => scope,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    No,
    Same,
    Twin(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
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

#[derive(Debug)]
pub struct Parameter {
    pub name: &'static str,
    pub location: Location,
    pub required: Option<bool>,
    pub description: Option<&'static str>,
    pub deprecated: bool,
    pub schema: Schema,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Path,
    Query,
    Header,
}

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

#[derive(Debug)]
pub struct Body {
    pub required: bool,
    pub content: &'static [Media],
}

#[derive(Debug)]
pub struct Media {
    pub media_type: &'static str,
    pub schema: Schema,
}

#[derive(Debug)]
pub struct Response {
    pub status: &'static str,
    pub kind: Reply,
}

#[derive(Debug)]
pub enum Reply {
    Error,
    Described {
        description: &'static str,
        content: &'static [Media],
    },
}

#[derive(Debug)]
pub struct WebSocket {
    pub path: &'static str,
    pub id: &'static str,
    pub needs: Needs,
    pub summary: &'static str,
    pub origin: &'static str,
    pub client: Schema,
    pub server: Schema,
    pub binary: &'static str,
}

pub const TITLE: &str = "WordPerch setup and library";
pub const VERSION: &str = "2.0.0";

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
    if matches!(operation.needs, Needs::Nobody(_)) {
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
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}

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
        other @ (Value::Null | Value::Bool(_) | Value::Number(_)) => other.to_string(),
    }
}

fn compact_string(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}
