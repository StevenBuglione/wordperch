use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde_json::{Map, Value};

use super::models::{Kind, Models, Variant, split_null};
use super::names::{member, pascal, quote};

struct Field {
    key: String,
    name: String,
    dart: String,
    nullable: bool,
    required: bool,
    kind: Kind,
    default: Option<String>,
}

fn default_literal(value: &Value, dart: &str) -> Option<String> {
    match (value, dart) {
        (Value::Bool(b), "bool") => Some(b.to_string()),
        (Value::Number(n), "int" | "double") => Some(n.to_string()),
        (Value::String(s), "String") => Some(quote(s)),
        _ => None,
    }
}

impl Models<'_> {
    pub(super) fn class(
        &mut self,
        dart: &str,
        properties: &Map<String, Value>,
        required: &BTreeSet<String>,
    ) -> anyhow::Result<()> {
        let variant = self.variants.get(dart).cloned();
        let fields = self.fields(dart, properties, required, variant.as_ref())?;
        let mut out = String::new();
        constructor(&mut out, dart, variant.as_ref(), &fields);
        from_json(&mut out, dart, variant.as_ref(), &fields);
        to_json(&mut out, variant.as_ref(), &fields);
        self.out.push_str(&out);
        Ok(())
    }

    fn fields(
        &mut self,
        dart: &str,
        properties: &Map<String, Value>,
        required: &BTreeSet<String>,
        variant: Option<&Variant>,
    ) -> anyhow::Result<Vec<Field>> {
        let mut fields = Vec::new();
        let mut used = BTreeSet::new();
        for (key, schema) in properties {
            if variant.is_some_and(|v| v.property == *key) {
                continue;
            }
            let (base, null) = split_null(schema);
            let kind = self.kind(&base, &format!("{dart}{}", pascal(key)))?;
            let is_required = required.contains(key);
            let default = base
                .get("default")
                .filter(|_| !is_required && !null)
                .and_then(|d| default_literal(d, &kind.dart));
            let mut name = member(key);
            while !used.insert(name.clone()) {
                name.push('_');
            }
            let nullable = null || (!is_required && default.is_none());
            fields.push(Field {
                key: key.clone(),
                name,
                dart: format!("{}{}", kind.dart, if nullable { "?" } else { "" }),
                nullable,
                required: is_required,
                kind,
                default,
            });
        }
        Ok(fields)
    }
}

fn constructor(out: &mut String, dart: &str, variant: Option<&Variant>, fields: &[Field]) {
    let _ = match variant {
        Some(v) => writeln!(out, "final class {dart} extends {} {{", v.parent),
        None => writeln!(out, "final class {dart} {{"),
    };
    if fields.is_empty() {
        let _ = writeln!(out, "  const {dart}();");
        return;
    }
    let _ = writeln!(out, "  const {dart}({{");
    for f in fields {
        let _ = match (&f.default, f.required || !f.nullable) {
            (Some(default), _) => writeln!(out, "    this.{} = {default},", f.name),
            (None, true) => writeln!(out, "    required this.{},", f.name),
            (None, false) => writeln!(out, "    this.{},", f.name),
        };
    }
    out.push_str("  });\n");
}

fn from_json(out: &mut String, dart: &str, variant: Option<&Variant>, fields: &[Field]) {
    let _ = match variant {
        Some(v) => writeln!(
            out,
            "\n  factory {dart}.fromJson(Json json) => json[{key}] != {tag}\n      \
             ? throw const FormatException({key})\n      : {dart}(",
            key = quote(&v.property),
            tag = quote(&v.tag),
        ),
        None => writeln!(out, "\n  factory {dart}.fromJson(Json json) => {dart}("),
    };
    for f in fields {
        let key = quote(&f.key);
        let decode = f.kind.decode.replace('@', "v");
        let value = if f.nullable || f.default.is_some() {
            let fallback = f.default.clone().unwrap_or_else(|| "null".into());
            format!("switch (json[{key}]) {{ null => {fallback}, final v => {decode} }}")
        } else {
            format!("switch (json[{key}]) {{ final v? => {decode}, _ => throw const FormatException({key}) }}")
        };
        let _ = writeln!(out, "    {}: {value},", f.name);
    }
    out.push_str("  );\n\n");
    for f in fields {
        let _ = writeln!(out, "  final {} {};", f.dart, f.name);
    }
}

fn to_json(out: &mut String, variant: Option<&Variant>, fields: &[Field]) {
    if let Some(v) = variant {
        out.push_str("\n  @override\n  Json toJson() => {\n");
        let _ = writeln!(out, "    {}: {},", quote(&v.property), quote(&v.tag));
    } else {
        out.push_str("\n  Json toJson() => {\n");
    }
    for f in fields {
        let key = quote(&f.key);
        let encode = f.kind.encode.replace('@', &f.name);
        if f.nullable && !f.required {
            let _ = writeln!(
                out,
                "    if ({} != null) {key}: {},",
                f.name,
                f.kind.encode.replace('@', &format!("{}!", f.name))
            );
        } else if f.nullable {
            let _ = writeln!(
                out,
                "    {key}: {} == null ? null : {},",
                f.name,
                f.kind.encode.replace('@', &format!("{}!", f.name))
            );
        } else {
            let _ = writeln!(out, "    {key}: {encode},");
        }
    }
    out.push_str("  };\n}\n\n");
}
