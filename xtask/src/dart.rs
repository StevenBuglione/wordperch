use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, bail};
use serde_json::{Map, Value};

use crate::contract::{CONTRACT, root};

const OUT: &str = "apps/flutter/lib/data/api";

pub(crate) fn run(check: bool) -> anyhow::Result<()> {
    let contract: Value = serde_json::from_slice(&fs::read(root().join(CONTRACT)).context("reading the contract")?)?;
    let files = generate(&contract)?;
    let dir = root().join(OUT);
    let mut stale = Vec::new();
    for (name, text) in &files {
        let path: PathBuf = dir.join(name);
        if check {
            if fs::read_to_string(&path).unwrap_or_default() != *text {
                stale.push(name.clone());
            }
        } else {
            fs::create_dir_all(&dir)?;
            fs::write(&path, text)?;
        }
    }
    if !stale.is_empty() {
        bail!(
            "{} out of date with the contract; run `tools/dev/cargo xtask dart`",
            stale.join(", ")
        );
    }
    eprintln!(
        "dart: {} {} libraries in {OUT}",
        if check { "checked" } else { "wrote" },
        files.len()
    );
    Ok(())
}

pub(crate) fn generate(contract: &Value) -> anyhow::Result<BTreeMap<String, String>> {
    let empty = Map::new();
    let schemas = contract
        .pointer("/components/schemas")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let mut models = Models {
        schemas,
        out: String::new(),
        done: BTreeSet::new(),
        names: BTreeMap::new(),
        variants: BTreeMap::new(),
    };
    for name in schemas.keys() {
        models.names.insert(name.clone(), class_name(name));
    }
    for (name, schema) in schemas {
        let Some(discriminator) = schema.get("discriminator") else {
            continue;
        };
        let property = discriminator["propertyName"]
            .as_str()
            .context("discriminator propertyName")?;
        for (tag, target) in discriminator["mapping"].as_object().context("discriminator mapping")? {
            let variant = models.ref_name(target.as_str().unwrap_or_default())?;
            let union = Variant {
                parent: models.names[name].clone(),
                property: property.to_owned(),
                tag: tag.clone(),
            };
            if models.variants.insert(variant.clone(), union).is_some() {
                bail!("{variant} is a variant of two unions");
            }
        }
    }
    for (name, schema) in schemas {
        models.component(name, schema)?;
    }
    let operations = operations(contract)?;
    let calls = calls(contract, &models)?;
    let mut files = BTreeMap::new();
    files.insert("operations.g.dart".into(), operations);
    let mut text = String::new();
    text.push_str("library;\n\nimport '../api.dart' show Json;\n\n");
    text.push_str(WIRE_HELPERS);
    text.push_str(&models.out);
    files.insert("models.g.dart".into(), text);
    files.insert("calls.g.dart".into(), calls);
    for text in files.values_mut() {
        let end = text.trim_end().len();
        text.truncate(end);
        text.push('\n');
    }
    Ok(files)
}

const WIRE_HELPERS: &str = r"double _number(Object? value) => (value as num).toDouble();

";

fn operations(contract: &Value) -> anyhow::Result<String> {
    let mut out = String::from("library;\n\nenum Operation {\n");
    let mut same = Vec::new();
    let mut twins = Vec::new();
    let mut ids = BTreeSet::new();
    let mut entries = Vec::new();
    for (path, method, op) in each_operation(contract) {
        let id = op["operationId"].as_str().context("operationId")?;
        if !ids.insert(id.to_owned()) || !id.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
            bail!("invalid or repeated operationId {id}");
        }
        entries.push(format!("  {id}('{}', '{path}')", method.to_ascii_uppercase()));
        match op.get("x-wordperch-display").and_then(Value::as_str) {
            Some("same") => same.push(id.to_owned()),
            Some(twin) => twins.push((id.to_owned(), twin.to_owned())),
            None => {}
        }
    }
    out.push_str(&entries.join(",\n"));
    out.push_str(";\n\n  const Operation(this.method, this.path);\n  final String method, path;\n}\n\n");
    if let Some(sockets) = contract.get("x-wordperch-websockets").and_then(Value::as_object)
        && !sockets.is_empty()
    {
        out.push_str("enum WebSocketRoute {\n");
        let mut entries = Vec::new();
        for (path, socket) in sockets {
            let id = socket["id"].as_str().context("WebSocket id")?;
            let mut entry = String::new();
            let _ = write!(entry, "  {id}('{path}')");
            entries.push(entry);
        }
        out.push_str(&entries.join(",\n"));
        out.push_str(";\n\n  const WebSocketRoute(this.path);\n  final String path;\n}\n\n");
    }
    out.push_str(
        "Operation forDisplay(Operation operation) {\n  \
         if (operation.path == '/api/v2/display' || operation.path.startsWith('/api/v2/display/')) {\n    \
         return operation;\n  }\n  return switch (operation) {\n",
    );
    if !same.is_empty() {
        let list: Vec<String> = same.iter().map(|id| format!("Operation.{id}")).collect();
        let _ = writeln!(out, "    {} => operation,", list.join(" ||\n    "));
    }
    for (id, twin) in &twins {
        if !ids.contains(twin) {
            bail!("{id}'s display twin {twin} is not an operation");
        }
        let _ = writeln!(out, "    Operation.{id} => Operation.{twin},");
    }
    out.push_str("    _ => throw UnsupportedError('Unavailable on a shared display'),\n  };\n}\n\n");
    out.push_str(
        "Operation? operationFor(String method, String path) {\n  \
         final segments = path.split('/');\n  \
         for (final operation in Operation.values) {\n    \
         if (operation.method != method) continue;\n    \
         final template = operation.path.split('/');\n    \
         if (template.length != segments.length) continue;\n    \
         var matches = true;\n    \
         for (var i = 0; i < template.length && matches; i++) {\n      \
         matches = template[i].startsWith('{') ? segments[i].isNotEmpty : template[i] == segments[i];\n    \
         }\n    \
         if (matches) return operation;\n  \
         }\n  \
         return null;\n}\n",
    );
    Ok(out)
}

fn each_operation(contract: &Value) -> Vec<(&str, &str, &Value)> {
    let mut list = Vec::new();
    if let Some(paths) = contract.get("paths").and_then(Value::as_object) {
        for (path, item) in paths {
            if let Some(item) = item.as_object() {
                for (method, op) in item {
                    if method != "parameters" {
                        list.push((path.as_str(), method.as_str(), op));
                    }
                }
            }
        }
    }
    list
}

struct Models<'a> {
    schemas: &'a Map<String, Value>,
    out: String,
    done: BTreeSet<String>,
    names: BTreeMap<String, String>,
    variants: BTreeMap<String, Variant>,
}

#[derive(Clone)]
struct Variant {
    parent: String,
    property: String,
    tag: String,
}

struct Kind {
    dart: String,
    decode: String,
    encode: String,
}

const DART_CORE: &[&str] = &[
    "Error",
    "Exception",
    "Object",
    "Type",
    "Function",
    "Record",
    "Duration",
    "Uri",
    "Map",
    "List",
    "Set",
    "Iterable",
    "Iterator",
    "Pattern",
    "Match",
    "RegExp",
    "Symbol",
    "Stream",
    "Future",
    "Sink",
    "Comparable",
    "Enum",
    "Null",
    "Never",
    "Invocation",
    "StackTrace",
    "DateTime",
    "BigInt",
    "Runes",
    "StringBuffer",
    "Expando",
    "WeakReference",
    "Finalizer",
    "Json",
    "String",
    "Operation",
];

fn class_name(component: &str) -> String {
    let base = pascal(component);
    if DART_CORE.contains(&base.as_str()) {
        format!("Api{base}")
    } else {
        base
    }
}

const DART_RESERVED: &[&str] = &[
    "assert",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "for",
    "if",
    "in",
    "is",
    "new",
    "null",
    "rethrow",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "var",
    "void",
    "while",
    "with",
    "await",
    "yield",
    "hashCode",
    "runtimeType",
    "toString",
    "toJson",
    "fromJson",
    "noSuchMethod",
    "values",
    "index",
    "wire",
    "name",
];

fn member(name: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for (i, c) in name.chars().enumerate() {
        if !c.is_ascii_alphanumeric() {
            upper = i > 0;
            continue;
        }
        if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else if out.is_empty() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'v');
    }
    if DART_RESERVED.contains(&out.as_str()) {
        out.push('_');
    }
    out
}

fn pascal(text: &str) -> String {
    let mut out = String::new();
    let mut upper = true;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            if upper {
                out.push(c.to_ascii_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        } else {
            upper = true;
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'V');
    }
    out
}

fn quote(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('$', "\\$")
        .replace('\n', "\\n");
    format!("'{escaped}'")
}

fn split_null(schema: &Value) -> (Value, bool) {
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
            for (k, v) in object {
                if k != key {
                    merged.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            return (Value::Object(merged), true);
        }
    }
    (schema.clone(), false)
}

impl Models<'_> {
    fn component(&mut self, name: &str, schema: &Value) -> anyhow::Result<()> {
        let dart = self.names[name].clone();
        self.declare(&dart, schema)
    }

    fn declare(&mut self, dart: &str, schema: &Value) -> anyhow::Result<()> {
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

    fn resolve(&self, reference: &str) -> anyhow::Result<&Value> {
        let name = reference.rsplit('/').next().unwrap_or_default();
        self.schemas
            .get(name)
            .with_context(|| format!("unknown schema {reference}"))
    }

    fn ref_decode(&self, reference: &str) -> anyhow::Result<(String, String)> {
        let dart = self.ref_name(reference)?;
        let kind = self.named_kind(&dart, &self.resolve(reference)?.clone());
        Ok((dart, kind.decode))
    }

    fn ref_name(&self, reference: &str) -> anyhow::Result<String> {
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

    #[expect(clippy::too_many_lines, reason = "one generator, read top to bottom")]
    fn class(
        &mut self,
        dart: &str,
        properties: &Map<String, Value>,
        required: &BTreeSet<String>,
    ) -> anyhow::Result<()> {
        struct Field {
            key: String,
            name: String,
            dart: String,
            nullable: bool,
            required: bool,
            kind: Kind,
            default: Option<String>,
        }
        let mut fields = Vec::new();
        let mut used = BTreeSet::new();
        let variant = self.variants.get(dart).cloned();
        for (key, schema) in properties {
            if variant.as_ref().is_some_and(|v| v.property == *key) {
                continue;
            }
            let (base, null) = split_null(schema);
            let kind = self.kind(&base, &format!("{dart}{}", pascal(key)))?;
            let is_required = required.contains(key);
            let default = base
                .get("default")
                .filter(|_| !is_required && !null)
                .and_then(|d| match d {
                    Value::Bool(b) if kind.dart == "bool" => Some(b.to_string()),
                    Value::Number(n) if kind.dart == "int" || kind.dart == "double" => Some(n.to_string()),
                    Value::String(s) if kind.dart == "String" => Some(quote(s)),
                    _ => None,
                });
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
        let mut out = String::new();
        match &variant {
            Some(v) => {
                let _ = writeln!(out, "final class {dart} extends {} {{", v.parent);
            }
            None => {
                let _ = writeln!(out, "final class {dart} {{");
            }
        }
        if fields.is_empty() {
            let _ = writeln!(out, "  const {dart}();");
        } else {
            let _ = writeln!(out, "  const {dart}({{");
            for f in &fields {
                match (&f.default, f.required || !f.nullable) {
                    (Some(default), _) => {
                        let _ = writeln!(out, "    this.{} = {default},", f.name);
                    }
                    (None, true) => {
                        let _ = writeln!(out, "    required this.{},", f.name);
                    }
                    (None, false) => {
                        let _ = writeln!(out, "    this.{},", f.name);
                    }
                }
            }
            out.push_str("  });\n");
        }
        match &variant {
            Some(v) => {
                let _ = writeln!(
                    out,
                    "\n  factory {dart}.fromJson(Json json) => json[{key}] != {tag}\n      \
                     ? throw const FormatException({key})\n      : {dart}(",
                    key = quote(&v.property),
                    tag = quote(&v.tag),
                );
            }
            None => {
                let _ = writeln!(out, "\n  factory {dart}.fromJson(Json json) => {dart}(");
            }
        }
        for f in &fields {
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
        for f in &fields {
            let _ = writeln!(out, "  final {} {};", f.dart, f.name);
        }
        if let Some(v) = &variant {
            out.push_str("\n  @override\n  Json toJson() => {\n");
            let _ = writeln!(out, "    {}: {},", quote(&v.property), quote(&v.tag));
        } else {
            out.push_str("\n  Json toJson() => {\n");
        }
        for f in &fields {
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
        self.out.push_str(&out);
        Ok(())
    }

    fn kind(&mut self, schema: &Value, inline_name: &str) -> anyhow::Result<Kind> {
        let simple = |dart: &str, decode: &str| Kind {
            dart: dart.into(),
            decode: decode.into(),
            encode: "@".into(),
        };
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            let target = self.resolve(reference)?.clone();
            let dart = self.ref_name(reference)?;
            return Ok(self.named_kind(&dart, &target));
        }
        let kind = schema.get("type").and_then(Value::as_str).unwrap_or_default();
        Ok(match kind {
            "string" if schema.get("enum").is_some() => {
                self.declare(inline_name, schema)?;
                Kind {
                    dart: inline_name.into(),
                    decode: format!("{inline_name}.fromJson(@)"),
                    encode: "@.toJson()".into(),
                }
            }
            "string" => simple("String", "@ as String"),
            "integer" => simple("int", "(@ as num).toInt()"),
            "number" => simple("double", "_number(@)"),
            "boolean" => simple("bool", "@ as bool"),
            "array" => {
                let items = schema.get("items").cloned().unwrap_or(Value::Object(Map::new()));
                let (items, null) = split_null(&items);
                let inner = self.kind(&items, &format!("{inline_name}Item"))?;
                let item_dart = format!("{}{}", inner.dart, if null { "?" } else { "" });
                let decode_item = if null {
                    format!("e == null ? null : {}", inner.decode.replace('@', "e"))
                } else {
                    inner.decode.replace('@', "e")
                };
                let encode_item = if null {
                    format!("e == null ? null : {}", inner.encode.replace('@', "e!"))
                } else {
                    inner.encode.replace('@', "e")
                };
                Kind {
                    dart: format!("List<{item_dart}>"),
                    decode: format!("[for (final e in @ as List) {decode_item}]"),
                    encode: if encode_item == "e" {
                        "@".into()
                    } else {
                        format!("[for (final e in @) {encode_item}]")
                    },
                }
            }
            "object" if schema.get("properties").is_some() => {
                self.declare(inline_name, schema)?;
                Kind {
                    dart: inline_name.into(),
                    decode: format!("{inline_name}.fromJson(@ as Json)"),
                    encode: "@.toJson()".into(),
                }
            }
            "object" if schema.get("additionalProperties").is_some_and(Value::is_object) => {
                let inner = self.kind(&schema["additionalProperties"], &format!("{inline_name}Value"))?;
                Kind {
                    dart: format!("Map<String, {}>", inner.dart),
                    decode: format!(
                        "{{for (final e in (@ as Map).entries) e.key as String: {}}}",
                        inner.decode.replace('@', "e.value")
                    ),
                    encode: if inner.encode == "@" {
                        "@".into()
                    } else {
                        format!(
                            "{{for (final e in @.entries) e.key: {}}}",
                            inner.encode.replace('@', "e.value")
                        )
                    },
                }
            }
            "object" => simple("Json", "@ as Json"),
            _ => Kind {
                dart: "Object".into(),
                decode: "@ as Object".into(),
                encode: "@".into(),
            },
        })
    }

    fn named_kind(&self, dart: &str, target: &Value) -> Kind {
        let decode = if target.get("enum").is_some() {
            format!("{dart}.fromJson(@)")
        } else if target.get("properties").is_some()
            || target.get("allOf").is_some()
            || target.get("discriminator").is_some()
        {
            format!("{dart}.fromJson(@ as Json)")
        } else if target.get("$ref").is_some() {
            let inner = target["$ref"].as_str().unwrap_or_default();
            return self.resolve(inner).map_or_else(
                |_| Kind {
                    dart: dart.into(),
                    decode: "@".into(),
                    encode: "@".into(),
                },
                |t| self.named_kind(dart, &t.clone()),
            );
        } else {
            format!("{dart}.fromJson(@)")
        };
        Kind {
            dart: dart.into(),
            decode,
            encode: "@.toJson()".into(),
        }
    }
}

#[expect(clippy::too_many_lines, reason = "one generator, read top to bottom")]
fn calls(contract: &Value, models: &Models<'_>) -> anyhow::Result<String> {
    let mut out = String::new();
    out.push_str(
        "library;\n\nimport 'dart:async';\nimport 'dart:convert';\nimport 'dart:typed_data';\n\nimport '../api.dart';\nimport 'models.g.dart';\n\n\
         T _decode<T>(T Function() read) {\n  try {\n    return read();\n  } on FormatException {\n    \
         throw const ApiFailure(502, 'invalid_response');\n  } on TypeError {\n    \
         throw const ApiFailure(502, 'invalid_response');\n  }\n}\n\n\
         Object? _json(Reply reply) => jsonDecode(utf8.decode(reply.bytes));\n\n\
         Object? _line(Uint8List line) => jsonDecode(utf8.decode(line));\n\n\
         final class ApiCalls {\n  const ApiCalls(this.api);\n  final Api api;\n\n",
    );
    let shared = |path: &str| -> Vec<Value> {
        contract
            .pointer(&format!(
                "/paths/{}/parameters",
                path.replace('~', "~0").replace('/', "~1")
            ))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    for (path, _method, op) in each_operation(contract) {
        let id = op["operationId"].as_str().unwrap_or_default();
        let mut parameters: Vec<Value> = shared(path);
        parameters.extend(
            op.get("parameters")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
        );
        let mut args = Vec::new();
        let mut path_map = Vec::new();
        let mut query_map = Vec::new();
        let mut used = BTreeSet::new();
        for p in &parameters {
            let name = p["name"].as_str().unwrap_or_default();
            let location = p["in"].as_str().unwrap_or_default();
            let mut ident = member(name);
            while !used.insert(ident.clone()) {
                ident.push('_');
            }
            let integer = p.pointer("/schema/type") == Some(&Value::from("integer"));
            match location {
                "path" => {
                    args.push(format!("required String {ident}"));
                    path_map.push(format!("{}: {ident}", quote(name)));
                }
                "query" => {
                    let required = p.get("required") == Some(&Value::Bool(true));
                    let ty = if integer { "int" } else { "String" };
                    if required {
                        args.push(format!("required {ty} {ident}"));
                        query_map.push(format!(
                            "{}: {ident}{}",
                            quote(name),
                            if integer { ".toString()" } else { "" }
                        ));
                    } else {
                        args.push(format!("{ty}? {ident}"));
                        query_map.push(format!(
                            "{}: ?{ident}{}",
                            quote(name),
                            if integer { "?.toString()" } else { "" }
                        ));
                    }
                }
                _ => {}
            }
        }
        let mut body_arg = String::new();
        if let Some(body) = op.get("requestBody") {
            let json = body.pointer("/content/application~1json/schema");
            let required = body.get("required") == Some(&Value::Bool(true));
            match json.and_then(|s| s.get("$ref")).and_then(Value::as_str) {
                Some(reference) => {
                    let dart = models.ref_name(reference)?;
                    args.push(if required {
                        format!("required {dart} body")
                    } else {
                        format!("{dart}? body")
                    });
                    body_arg = if required {
                        "body: body.toJson(), ".into()
                    } else {
                        "body: body?.toJson(), ".into()
                    };
                }
                None if json.is_some() => {
                    args.push(if required {
                        "required Object body".into()
                    } else {
                        "Object? body".into()
                    });
                    body_arg = "body: body, ".into();
                }
                None => {
                    args.push("required Uint8List bytes".into());
                    body_arg = if id == "addReaderFont" {
                        "fontFile: bytes, ".into()
                    } else {
                        "archive: bytes, ".into()
                    };
                }
            }
        }
        args.push("String? reader".into());
        let path_arg = if path_map.is_empty() {
            String::new()
        } else {
            format!("path: {{{}}}, ", path_map.join(", "))
        };
        let query_arg = if query_map.is_empty() {
            String::new()
        } else {
            format!("query: {{{}}}, ", query_map.join(", "))
        };
        let success = op
            .get("responses")
            .and_then(Value::as_object)
            .and_then(|r| r.iter().find(|(status, _)| status.starts_with('2')))
            .map(|(_, r)| r.clone());
        if let Some(reference) = success
            .as_ref()
            .and_then(|r| r.pointer("/content/application~1x-ndjson/schema/$ref"))
            .and_then(Value::as_str)
        {
            let (dart, decode) = models.ref_decode(reference)?;
            args.extend([
                "Completer<void>? cancellation".to_owned(),
                "Duration? requestTimeout".to_owned(),
                "int? lineLimit".to_owned(),
                "int? limit".to_owned(),
            ]);
            let _ = writeln!(
                out,
                "  Stream<{dart}> {id}({{{}}}) => api\n      .lines(Operation.{id}, {path_arg}{query_arg}{body_arg}reader: reader, \
                 cancellation: cancellation, requestTimeout: requestTimeout, lineLimit: lineLimit, limit: limit)\n      \
                 .map((line) => _decode(() => {}));\n",
                args.join(", "),
                decode.replace('@', "_line(line)")
            );
            continue;
        }
        let schema = success
            .as_ref()
            .and_then(|r| r.pointer("/content/application~1json/schema"))
            .cloned();
        let has_content = success.as_ref().and_then(|r| r.get("content")).is_some();
        let (ret, read) = match schema.as_ref().and_then(|s| s.get("$ref")).and_then(Value::as_str) {
            Some(reference) => {
                let (dart, decode) = models.ref_decode(reference)?;
                (dart, format!("_decode(() => {})", decode.replace('@', "_json(reply)")))
            }
            None => match schema
                .as_ref()
                .filter(|s| s.get("type") == Some(&Value::from("array")))
                .and_then(|s| s.pointer("/items/$ref"))
                .and_then(Value::as_str)
            {
                Some(reference) => {
                    let (dart, decode) = models.ref_decode(reference)?;
                    (
                        format!("List<{dart}>"),
                        format!(
                            "_decode(() => [for (final e in _json(reply) as List) {}])",
                            decode.replace('@', "e")
                        ),
                    )
                }
                None if has_content => ("Reply".into(), "reply".into()),
                None => ("void".into(), String::new()),
            },
        };
        let params = if args.is_empty() {
            String::new()
        } else {
            format!("{{{}}}", args.join(", "))
        };
        let _ = writeln!(out, "  Future<{ret}> {id}({params}) async {{");
        let call = format!("api.call(Operation.{id}, {path_arg}{query_arg}{body_arg}reader: reader)");
        if ret == "void" {
            let _ = writeln!(out, "    await {call};");
        } else if read == "reply" {
            let _ = writeln!(out, "    return {call};");
        } else {
            let _ = writeln!(out, "    final reply = await {call};\n    return {read};");
        }
        out.push_str("  }\n\n");
    }
    out.push_str("}\n\n");
    out.push_str(&replies(contract, models)?);
    Ok(out)
}

fn replies(contract: &Value, models: &Models<'_>) -> anyhow::Result<String> {
    let mut out = String::from(
        "Object? decodeReply(Operation operation, int status, Object? json) {\n  \
         if (status >= 400) return ApiError.fromJson(json as Json);\n  \
         return switch ((operation, status)) {\n",
    );
    for (_path, _method, op) in each_operation(contract) {
        let id = op["operationId"].as_str().unwrap_or_default();
        let Some(responses) = op.get("responses").and_then(Value::as_object) else {
            continue;
        };
        for (status, reply) in responses {
            if !status.starts_with('2') && !status.starts_with('3') {
                continue;
            }
            let Some(schema) = reply.pointer("/content/application~1json/schema") else {
                continue;
            };
            let decode = if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
                models.ref_decode(reference)?.1.replace('@', "json")
            } else if let Some(reference) = schema.pointer("/items/$ref").and_then(Value::as_str) {
                format!(
                    "[for (final e in json as List) {}]",
                    models.ref_decode(reference)?.1.replace('@', "e")
                )
            } else {
                "json".into()
            };
            let _ = writeln!(out, "    (Operation.{id}, {status}) => {decode},");
        }
    }
    out.push_str("    _ => json,\n  };\n}\n\n");
    out.push_str("Object? decodeStreamLine(Operation operation, Object? json) => switch (operation) {\n");
    for (_path, _method, op) in each_operation(contract) {
        let id = op["operationId"].as_str().unwrap_or_default();
        let Some(responses) = op.get("responses").and_then(Value::as_object) else {
            continue;
        };
        for (status, reply) in responses {
            if !status.starts_with('2') {
                continue;
            }
            if let Some(reference) = reply
                .pointer("/content/application~1x-ndjson/schema/$ref")
                .and_then(Value::as_str)
            {
                let decode = models.ref_decode(reference)?.1.replace('@', "json");
                let _ = writeln!(out, "  Operation.{id} => {decode},");
            }
        }
    }
    out.push_str("  _ => throw FormatException('No JSON lines from $operation'),\n};\n");
    Ok(out)
}
