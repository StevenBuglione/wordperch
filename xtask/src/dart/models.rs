use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use anyhow::Context;
use serde_json::{Map, Value};

use super::names::{member, quote};

pub(super) struct Models<'a> {
    pub(super) schemas: &'a Map<String, Value>,
    pub(super) out: String,
    pub(super) done: BTreeSet<String>,
    pub(super) names: BTreeMap<String, String>,
    pub(super) variants: BTreeMap<String, Variant>,
}

#[derive(Clone)]
pub(super) struct Variant {
    pub(super) parent: String,
    pub(super) property: String,
    pub(super) tag: String,
}

pub(super) struct Kind {
    pub(super) dart: String,
    pub(super) decode: String,
    pub(super) encode: String,
}

pub(super) fn split_null(schema: &Value) -> (Value, bool) {
    let Some(object) = schema.as_object() else {
        return (schema.clone(), false);
    };
    if let Some(Value::Array(kinds)) = object.get("type")
        && kinds.len() == 2
        && kinds.contains(&Value::from("null"))
    {
        let mut base = object.clone();
        base.insert(
            "type".into(),
            kinds.iter().find(|k| *k != "null").cloned().unwrap_or_default(),
        );
        if let Some(Value::Array(values)) = base.get_mut("enum") {
            values.retain(|v| !v.is_null());
        }
        return (Value::Object(base), true);
    }
    for key in ["oneOf", "anyOf"] {
        let null = serde_json::json!({ "type": "null" });
        if let Some(Value::Array(alternatives)) = object.get(key)
            && alternatives.len() == 2
            && alternatives.contains(&null)
        {
            let other = alternatives.iter().find(|a| **a != null).cloned().unwrap_or_default();
            let mut merged = other.as_object().cloned().unwrap_or_default();
            for (k, v) in object.iter().filter(|(k, _)| *k != key) {
                merged.entry(k.clone()).or_insert_with(|| v.clone());
            }
            return (Value::Object(merged), true);
        }
    }
    (schema.clone(), false)
}

impl Models<'_> {
    pub(super) fn component(&mut self, name: &str, schema: &Value) -> anyhow::Result<()> {
        let dart = self
            .names
            .get(name)
            .cloned()
            .with_context(|| format!("unknown schema {name}"))?;
        self.declare(&dart, schema)
    }

    pub(super) fn declare(&mut self, dart: &str, schema: &Value) -> anyhow::Result<()> {
        if !self.done.insert(dart.to_owned()) {
            return Ok(());
        }
        if let Some(discriminator) = schema.get("discriminator") {
            self.union(dart, discriminator)?;
            return Ok(());
        }
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str)
            && schema.as_object().is_some_and(|o| o.len() == 1)
        {
            let target = self.ref_name(reference)?;
            let _ = writeln!(self.out, "typedef {dart} = {target};\n");
            return Ok(());
        }
        if let Some(values) = schema.get("enum").and_then(Value::as_array)
            && schema.get("type") == Some(&Value::from("string"))
        {
            self.enumeration(dart, values);
            return Ok(());
        }
        let mut properties = Map::new();
        let mut required = BTreeSet::new();
        self.collect(schema, &mut properties, &mut required)?;
        if properties.is_empty() && schema.get("allOf").is_none() && schema.get("properties").is_none() {
            let kind = self.kind(schema, &format!("{dart}Value"))?;
            let _ = writeln!(
                self.out,
                "extension type const {dart}({} value) {{\n  factory {dart}.fromJson(Object? json) => {dart}({});\n  Object? toJson() => {};\n}}\n",
                kind.dart,
                if kind.dart == "Object" {
                    "json!".to_owned()
                } else {
                    kind.decode.replace('@', "json!")
                },
                kind.encode.replace('@', "value"),
            );
            return Ok(());
        }
        self.class(dart, &properties, &required)
    }

    fn collect(
        &mut self,
        schema: &Value,
        properties: &mut Map<String, Value>,
        required: &mut BTreeSet<String>,
    ) -> anyhow::Result<()> {
        if let Some(parts) = schema.get("allOf").and_then(Value::as_array) {
            for part in parts {
                let part = match part.get("$ref").and_then(Value::as_str) {
                    Some(reference) => self.resolve(reference)?.clone(),
                    None => part.clone(),
                };
                self.collect(&part, properties, required)?;
            }
        }
        if let Some(own) = schema.get("properties").and_then(Value::as_object) {
            for (k, v) in own {
                properties.insert(k.clone(), v.clone());
            }
        }
        if let Some(list) = schema.get("required").and_then(Value::as_array) {
            required.extend(list.iter().filter_map(Value::as_str).map(str::to_owned));
        }
        Ok(())
    }

    pub(super) fn resolve(&self, reference: &str) -> anyhow::Result<&Value> {
        let name = reference.rsplit('/').next().unwrap_or_default();
        self.schemas
            .get(name)
            .with_context(|| format!("unknown schema {reference}"))
    }

    pub(super) fn ref_decode(&self, reference: &str) -> anyhow::Result<(String, String)> {
        let dart = self.ref_name(reference)?;
        let kind = self.named_kind(&dart, &self.resolve(reference)?.clone());
        Ok((dart, kind.decode))
    }

    pub(super) fn ref_name(&self, reference: &str) -> anyhow::Result<String> {
        let name = reference.rsplit('/').next().unwrap_or_default();
        self.names
            .get(name)
            .cloned()
            .with_context(|| format!("unknown schema {reference}"))
    }

    fn union(&mut self, dart: &str, discriminator: &Value) -> anyhow::Result<()> {
        let property = quote(
            discriminator["propertyName"]
                .as_str()
                .context("discriminator propertyName")?,
        );
        let mut out = String::new();
        let _ = writeln!(
            out,
            "sealed class {dart} {{\n  const {dart}();\n\n  factory {dart}.fromJson(Json json) => switch (json[{property}]) {{"
        );
        for (tag, target) in discriminator["mapping"].as_object().context("discriminator mapping")? {
            let variant = self.ref_name(target.as_str().unwrap_or_default())?;
            let _ = writeln!(out, "    {} => {variant}.fromJson(json),", quote(tag));
        }
        let _ = writeln!(
            out,
            "    final v => throw FormatException('Unknown {dart}: $v'),\n  }};\n\n  Json toJson();\n}}\n"
        );
        self.out.push_str(&out);
        Ok(())
    }

    fn enumeration(&mut self, dart: &str, values: &[Value]) {
        let mut out = String::new();
        let _ = writeln!(out, "enum {dart} {{");
        let mut used = BTreeSet::new();
        let mut items = Vec::new();
        for value in values.iter().filter_map(Value::as_str) {
            let mut ident = member(&value.to_ascii_lowercase());
            if value.chars().any(|c| c.is_ascii_lowercase()) {
                ident = member(value);
            }
            while !used.insert(ident.clone()) {
                ident.push('_');
            }
            items.push(format!("  {ident}({})", quote(value)));
        }
        out.push_str(&items.join(",\n"));
        let _ = write!(
            out,
            ";\n\n  const {dart}(this.wire);\n  final String wire;\n\n  \
             static {dart} fromJson(Object? value) => values.firstWhere(\n    \
             (v) => v.wire == value,\n    \
             orElse: () => throw FormatException('Unknown {dart}: $value'),\n  );\n\n  \
             String toJson() => wire;\n}}\n\n"
        );
        self.out.push_str(&out);
    }
}
