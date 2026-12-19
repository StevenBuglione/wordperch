use serde_json::{Map, Value};

use super::models::{Kind, Models, split_null};

fn simple(dart: &str, decode: &str) -> Kind {
    Kind {
        dart: dart.into(),
        decode: decode.into(),
        encode: "@".into(),
    }
}

impl Models<'_> {
    pub(super) fn kind(&mut self, schema: &Value, inline_name: &str) -> anyhow::Result<Kind> {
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
            "array" => self.list_kind(schema, inline_name)?,
            "object" if schema.get("properties").is_some() => {
                self.declare(inline_name, schema)?;
                Kind {
                    dart: inline_name.into(),
                    decode: format!("{inline_name}.fromJson(@ as Json)"),
                    encode: "@.toJson()".into(),
                }
            }
            "object" if schema.get("additionalProperties").is_some_and(Value::is_object) => {
                self.map_kind(&schema["additionalProperties"], inline_name)?
            }
            "object" => simple("Json", "@ as Json"),
            _ => Kind {
                dart: "Object".into(),
                decode: "@ as Object".into(),
                encode: "@".into(),
            },
        })
    }

    fn list_kind(&mut self, schema: &Value, inline_name: &str) -> anyhow::Result<Kind> {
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
        Ok(Kind {
            dart: format!("List<{item_dart}>"),
            decode: format!("[for (final e in @ as List) {decode_item}]"),
            encode: if encode_item == "e" {
                "@".into()
            } else {
                format!("[for (final e in @) {encode_item}]")
            },
        })
    }

    fn map_kind(&mut self, values: &Value, inline_name: &str) -> anyhow::Result<Kind> {
        let inner = self.kind(values, &format!("{inline_name}Value"))?;
        Ok(Kind {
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
        })
    }

    pub(super) fn named_kind(&self, dart: &str, target: &Value) -> Kind {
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
