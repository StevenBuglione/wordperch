//! How AI tasks, threads and their events are written as JSON, in the two ways Kotlin writes them.
//!
//! A route's reply is written by Ktor's default JSON, which writes every field, a default or `null` included
//! ([`Mode::Full`]). The task stream (`AI_TASK_EVENTS`) and the JSON columns of `ai_task`, `ai_thread` and
//! `ai_message` leave out every field equal to its default ([`Mode::Lean`]): `encodeDefaults = false`. Every
//! nullable field of these types defaults to `null`, so a lean object leaves out its nulls too. Fields keep the order
//! of Kotlin's constructors; a polymorphic value's `type` comes first.

use serde_json::{Map, Value};

/// Which of Kotlin's two encodings to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Ktor's `DefaultJson`: every field.
    Full,
    /// `encodeDefaults = false`: fields equal to their default are left out.
    Lean,
}

/// A value written as Kotlin writes it.
pub trait Wire {
    fn wire(&self, mode: Mode) -> Value;
}

impl<T: Wire> Wire for Vec<T> {
    fn wire(&self, mode: Mode) -> Value {
        Value::Array(self.iter().map(|v| v.wire(mode)).collect())
    }
}

/// One object being written, field by field in constructor order.
pub(crate) struct Obj {
    map: Map<String, Value>,
    lean: bool,
}

impl Obj {
    pub(crate) fn new(mode: Mode) -> Self {
        Self {
            map: Map::new(),
            lean: mode == Mode::Lean,
        }
    }

    /// A polymorphic value: its `type` first.
    pub(crate) fn typed(mode: Mode, kind: &str) -> Self {
        Self::new(mode).put("type", kind)
    }

    /// A field with no default: always written.
    pub(crate) fn put(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.map.insert(key.to_owned(), value.into());
        self
    }

    /// A nullable field that defaults to `null`.
    pub(crate) fn opt(self, key: &str, value: Option<impl Into<Value>>) -> Self {
        match value {
            Some(value) => self.put(key, value),
            None if self.lean => self,
            None => self.put(key, Value::Null),
        }
    }

    /// A field with a default, left out of a lean object when it holds it.
    pub(crate) fn def(self, key: &str, value: impl Into<Value>, default: bool) -> Self {
        if self.lean && default {
            self
        } else {
            self.put(key, value)
        }
    }

    /// A nested value, written the same way.
    pub(crate) fn with(self, key: &str, value: &impl Wire, mode: Mode) -> Self {
        self.put(key, value.wire(mode))
    }

    /// A list that defaults to empty.
    pub(crate) fn list<T: Wire>(self, key: &str, items: &[T], mode: Mode) -> Self {
        let empty = items.is_empty();
        self.def(key, Value::Array(items.iter().map(|i| i.wire(mode)).collect()), empty)
    }

    /// A nullable nested value.
    pub(crate) fn nested<T: Wire>(self, key: &str, value: Option<&T>, mode: Mode) -> Self {
        self.opt(key, value.map(|v| v.wire(mode)))
    }

    pub(crate) fn done(self) -> Value {
        Value::Object(self.map)
    }
}

/// `value` as one compact JSON text.
pub fn text(value: &impl Wire, mode: Mode) -> String {
    value.wire(mode).to_string()
}

/// One line of the task stream: the event as `AI_TASK_EVENTS` writes it, and a newline.
pub fn line(event: &impl Wire) -> String {
    let mut line = text(event, Mode::Lean);
    line.push('\n');
    line
}

/// A list of strings.
pub(crate) fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().cloned().map(Value::String).collect())
}
