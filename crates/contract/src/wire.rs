use std::collections::BTreeMap;

pub use serde_json::{Map as Object, Value};
pub use wordperch_wire_derive::Wire;

pub trait Wire {
    fn reference(registry: &mut Registry) -> Value;
}

#[derive(Debug, Default)]
pub struct Registry {
    schemas: BTreeMap<String, Value>,
}

impl Registry {
    pub fn named(&mut self, name: &str, build: impl FnOnce(&mut Registry) -> Value) -> Value {
        if !self.schemas.contains_key(name) {
            self.schemas.insert(name.to_owned(), Value::Null);
            let schema = build(self);
            self.schemas.insert(name.to_owned(), schema);
        }
        serde_json::json!({ "$ref": format!("#/components/schemas/{name}") })
    }

    pub fn include<T: Wire>(&mut self) {
        T::reference(self);
    }

    #[must_use]
    pub fn schemas(&self) -> &BTreeMap<String, Value> {
        &self.schemas
    }
}

#[must_use]
#[expect(
    clippy::expect_used,
    reason = "a malformed literal is a bug in the source, caught by the contract test"
)]
pub fn raw(json: &str) -> Value {
    serde_json::from_str(json).expect("a wire schema literal is valid JSON")
}

pub type Reference = fn(&mut Registry) -> Value;

pub fn tagged(registry: &mut Registry, description: &str, property: &str, variants: &[(&str, Reference)]) -> Value {
    let mut alternatives = Vec::new();
    let mut mapping = Object::new();
    for (tag, reference) in variants {
        let alternative = reference(registry);
        mapping.insert((*tag).to_owned(), alternative.get("$ref").cloned().unwrap_or_default());
        alternatives.push(alternative);
    }
    serde_json::json!({
        "description": description,
        "oneOf": alternatives,
        "discriminator": { "propertyName": property, "mapping": mapping },
    })
}

pub fn annotate(schema: &mut Value, key: &str, value: Value) {
    if let Value::Object(object) = schema {
        object.insert(key.to_owned(), value);
    }
}

#[must_use]
pub fn nullable(schema: Value) -> Value {
    match schema {
        Value::Object(mut object)
            if object.get("type").is_some_and(Value::is_string)
                && !object.contains_key("enum")
                && !object.contains_key("const") =>
        {
            let kind = object.get("type").cloned().unwrap_or_default();
            object.insert("type".into(), serde_json::json!([kind, "null"]));
            Value::Object(object)
        }
        other => serde_json::json!({ "oneOf": [other, { "type": "null" }] }),
    }
}

fn simple(kind: &str) -> Value {
    serde_json::json!({ "type": kind })
}

macro_rules! simple_wire {
    ($kind:literal: $($ty:ty),*) => {$(
        impl Wire for $ty {
            fn reference(_: &mut Registry) -> Value {
                simple($kind)
            }
        }
    )*};
}

simple_wire!("string": String, str, char);
simple_wire!("integer": i8, i16, i32, i64, u8, u16, u32, u64, usize, isize);
simple_wire!("number": f32, f64);
simple_wire!("boolean": bool);

impl Wire for Value {
    fn reference(_: &mut Registry) -> Value {
        Value::Object(Object::new())
    }
}

impl<T: Wire + ?Sized> Wire for &T {
    fn reference(registry: &mut Registry) -> Value {
        T::reference(registry)
    }
}

impl<T: Wire + ?Sized> Wire for Box<T> {
    fn reference(registry: &mut Registry) -> Value {
        T::reference(registry)
    }
}

impl<T: Wire> Wire for Option<T> {
    fn reference(registry: &mut Registry) -> Value {
        nullable(T::reference(registry))
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn reference(registry: &mut Registry) -> Value {
        serde_json::json!({ "type": "array", "items": T::reference(registry) })
    }
}

impl<T: Wire> Wire for BTreeMap<String, T> {
    fn reference(registry: &mut Registry) -> Value {
        serde_json::json!({ "type": "object", "additionalProperties": T::reference(registry) })
    }
}
