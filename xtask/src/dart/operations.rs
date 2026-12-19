use std::collections::BTreeSet;
use std::fmt::Write as _;

use anyhow::{Context, bail};
use serde_json::Value;

use super::each_operation;

pub(super) fn operations(contract: &Value) -> anyhow::Result<String> {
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
