use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Full,
    Lean,
}

pub trait Wire {
    fn wire(&self, mode: Mode) -> Value;
}

impl<T: Wire> Wire for Vec<T> {
    fn wire(&self, mode: Mode) -> Value {
        Value::Array(self.iter().map(|v| v.wire(mode)).collect())
    }
}

#[derive(Debug)]
pub struct Obj {
    map: Map<String, Value>,
    lean: bool,
}

impl Obj {
    pub fn new(mode: Mode) -> Self {
        Self {
            map: Map::new(),
            lean: mode == Mode::Lean,
        }
    }

    pub(crate) fn typed(mode: Mode, kind: &str) -> Self {
        Self::new(mode).put("type", kind)
    }

    #[must_use]
    pub fn put(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.map.insert(key.to_owned(), value.into());
        self
    }

    #[must_use]
    pub(crate) fn only(self, key: &str, value: Option<bool>) -> Self {
        match value {
            Some(value) => self.put(key, value),
            None => self,
        }
    }

    #[must_use]
    pub fn opt(self, key: &str, value: Option<impl Into<Value>>) -> Self {
        match value {
            Some(value) => self.put(key, value),
            None if self.lean => self,
            None => self.put(key, Value::Null),
        }
    }

    #[must_use]
    pub(crate) fn some(self, key: &str, value: Option<&str>) -> Self {
        match value {
            Some(value) => self.put(key, value),
            None => self,
        }
    }

    #[must_use]
    pub fn def(self, key: &str, value: impl Into<Value>, default: bool) -> Self {
        if self.lean && default {
            self
        } else {
            self.put(key, value)
        }
    }

    #[must_use]
    pub(crate) fn with(self, key: &str, value: &impl Wire, mode: Mode) -> Self {
        self.put(key, value.wire(mode))
    }

    #[must_use]
    pub fn list<T: Wire>(self, key: &str, items: &[T], mode: Mode) -> Self {
        let empty = items.is_empty();
        self.def(key, Value::Array(items.iter().map(|i| i.wire(mode)).collect()), empty)
    }

    #[must_use]
    pub fn nested<T: Wire>(self, key: &str, value: Option<&T>, mode: Mode) -> Self {
        self.opt(key, value.map(|v| v.wire(mode)))
    }

    pub fn done(self) -> Value {
        Value::Object(self.map)
    }
}

pub fn text(value: &impl Wire, mode: Mode) -> String {
    value.wire(mode).to_string()
}

pub fn line(event: &impl Wire) -> String {
    let mut line = text(event, Mode::Lean);
    line.push('\n');
    line
}

pub fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().cloned().map(Value::String).collect())
}
