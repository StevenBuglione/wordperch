use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde_json::Value;

use super::each_operation;
use super::models::Models;
use super::names::{member, quote};

const PRELUDE: &str = "library;\n\nimport 'dart:async';\nimport 'dart:convert';\nimport 'dart:typed_data';\n\nimport '../api.dart';\nimport 'models.g.dart';\n\n\
     T _decode<T>(T Function() read) {\n  try {\n    return read();\n  } on FormatException {\n    \
     throw const ApiFailure(502, 'invalid_response');\n  } on TypeError {\n    \
     throw const ApiFailure(502, 'invalid_response');\n  }\n}\n\n\
     Object? _json(Reply reply) => jsonDecode(utf8.decode(reply.bytes));\n\n\
     Object? _line(Uint8List line) => jsonDecode(utf8.decode(line));\n\n\
     final class ApiCalls {\n  const ApiCalls(this.api);\n  final Api api;\n\n";

#[derive(Default)]
struct Arguments {
    declared: Vec<String>,
    path: Vec<String>,
    query: Vec<String>,
}

pub(super) fn calls(contract: &Value, models: &Models<'_>) -> anyhow::Result<String> {
    let mut out = String::new();
    out.push_str(PRELUDE);
    for (path, _method, op) in each_operation(contract) {
        call(&mut out, contract, path, op, models)?;
    }
    out.push_str("}\n\n");
    out.push_str(&replies(contract, models)?);
    Ok(out)
}

fn shared(contract: &Value, path: &str) -> Vec<Value> {
    contract
        .pointer(&format!(
            "/paths/{}/parameters",
            path.replace('~', "~0").replace('/', "~1")
        ))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn call(out: &mut String, contract: &Value, path: &str, op: &Value, models: &Models<'_>) -> anyhow::Result<()> {
    let id = op["operationId"].as_str().unwrap_or_default();
    let mut parameters: Vec<Value> = shared(contract, path);
    parameters.extend(
        op.get("parameters")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
    );
    let mut arguments = Arguments::default();
    let mut used = BTreeSet::new();
    for p in &parameters {
        parameter(p, &mut used, &mut arguments);
    }
    let body_arg = body_argument(op, id, models, &mut arguments.declared)?;
    let mut args = arguments.declared;
    args.push("String? reader".into());
    let path_arg = if arguments.path.is_empty() {
        String::new()
    } else {
        format!("path: {{{}}}, ", arguments.path.join(", "))
    };
    let query_arg = if arguments.query.is_empty() {
        String::new()
    } else {
        format!("query: {{{}}}, ", arguments.query.join(", "))
    };
    let named = format!("{path_arg}{query_arg}{body_arg}");
    let success = op
        .get("responses")
        .and_then(Value::as_object)
        .and_then(|r| r.iter().find(|(status, _)| status.starts_with('2')))
        .map(|(_, r)| r);
    if let Some(reference) = success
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
            "  Stream<{dart}> {id}({{{}}}) => api\n      .lines(Operation.{id}, {named}reader: reader, \
             cancellation: cancellation, requestTimeout: requestTimeout, lineLimit: lineLimit, limit: limit)\n      \
             .map((line) => _decode(() => {}));\n",
            args.join(", "),
            decode.replace('@', "_line(line)")
        );
        return Ok(());
    }
    let (ret, read) = returned(success, models)?;
    let params = if args.is_empty() {
        String::new()
    } else {
        format!("{{{}}}", args.join(", "))
    };
    let _ = writeln!(out, "  Future<{ret}> {id}({params}) async {{");
    let call = format!("api.call(Operation.{id}, {named}reader: reader)");
    if ret == "void" {
        let _ = writeln!(out, "    await {call};");
    } else if read == "reply" {
        let _ = writeln!(out, "    return {call};");
    } else {
        let _ = writeln!(out, "    final reply = await {call};\n    return {read};");
    }
    out.push_str("  }\n\n");
    Ok(())
}

fn parameter(p: &Value, used: &mut BTreeSet<String>, arguments: &mut Arguments) {
    let name = p["name"].as_str().unwrap_or_default();
    let location = p["in"].as_str().unwrap_or_default();
    let mut ident = member(name);
    while !used.insert(ident.clone()) {
        ident.push('_');
    }
    let integer = p.pointer("/schema/type") == Some(&Value::from("integer"));
    match location {
        "path" => {
            arguments.declared.push(format!("required String {ident}"));
            arguments.path.push(format!("{}: {ident}", quote(name)));
        }
        "query" => query(p, name, &ident, integer, arguments),
        _ => {}
    }
}

fn query(p: &Value, name: &str, ident: &str, integer: bool, arguments: &mut Arguments) {
    let required = p.get("required") == Some(&Value::Bool(true));
    let ty = if integer { "int" } else { "String" };
    if required {
        arguments.declared.push(format!("required {ty} {ident}"));
        arguments.query.push(format!(
            "{}: {ident}{}",
            quote(name),
            if integer { ".toString()" } else { "" }
        ));
    } else {
        arguments.declared.push(format!("{ty}? {ident}"));
        arguments.query.push(format!(
            "{}: ?{ident}{}",
            quote(name),
            if integer { "?.toString()" } else { "" }
        ));
    }
}

fn body_argument(op: &Value, id: &str, models: &Models<'_>, args: &mut Vec<String>) -> anyhow::Result<String> {
    let Some(body) = op.get("requestBody") else {
        return Ok(String::new());
    };
    let json = body.pointer("/content/application~1json/schema");
    let required = body.get("required") == Some(&Value::Bool(true));
    if let Some(reference) = json.and_then(|s| s.get("$ref")).and_then(Value::as_str) {
        let dart = models.ref_name(reference)?;
        args.push(if required {
            format!("required {dart} body")
        } else {
            format!("{dart}? body")
        });
        return Ok(if required {
            "body: body.toJson(), ".into()
        } else {
            "body: body?.toJson(), ".into()
        });
    }
    if json.is_some() {
        args.push(if required {
            "required Object body".into()
        } else {
            "Object? body".into()
        });
        return Ok("body: body, ".into());
    }
    args.push("required Uint8List bytes".into());
    Ok(if id == "addReaderFont" {
        "fontFile: bytes, ".into()
    } else {
        "archive: bytes, ".into()
    })
}

fn returned(success: Option<&Value>, models: &Models<'_>) -> anyhow::Result<(String, String)> {
    let schema = success.and_then(|r| r.pointer("/content/application~1json/schema"));
    let has_content = success.and_then(|r| r.get("content")).is_some();
    if let Some(reference) = schema.and_then(|s| s.get("$ref")).and_then(Value::as_str) {
        let (dart, decode) = models.ref_decode(reference)?;
        return Ok((dart, format!("_decode(() => {})", decode.replace('@', "_json(reply)"))));
    }
    if let Some(reference) = schema
        .filter(|s| s.get("type") == Some(&Value::from("array")))
        .and_then(|s| s.pointer("/items/$ref"))
        .and_then(Value::as_str)
    {
        let (dart, decode) = models.ref_decode(reference)?;
        return Ok((
            format!("List<{dart}>"),
            format!(
                "_decode(() => [for (final e in _json(reply) as List) {}])",
                decode.replace('@', "e")
            ),
        ));
    }
    Ok(if has_content {
        ("Reply".into(), "reply".into())
    } else {
        ("void".into(), String::new())
    })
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
