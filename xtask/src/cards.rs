use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};

use anyhow::{Context, bail, ensure};
use serde_json::{Map, Value};

use crate::contract::root;

const LIST: &str = "contracts/cards/stage.v1.json";
const RUST: &str = "crates/intelligence/src/voice/stage/cards.rs";
const DART: &str = "apps/flutter/lib/ui/a2ui/stage_cards.g.dart";

pub(crate) fn run(check: bool) -> anyhow::Result<()> {
    let list: Value = serde_json::from_slice(&fs::read(root().join(LIST)).context("reading the card list")?)?;
    let files = [(RUST, formatted(&rust(&list)?)?), (DART, dart(&list)?)];
    let mut stale = Vec::new();
    for (name, text) in &files {
        let path = root().join(name);
        if !check {
            fs::write(&path, text)?;
        } else if fs::read_to_string(&path).unwrap_or_default() != *text {
            stale.push(*name);
        }
    }
    ensure!(
        stale.is_empty(),
        "{} out of date with {LIST}; run `tools/dev/cargo xtask cards`",
        stale.join(", ")
    );
    let did = if check { "checked" } else { "wrote" };
    writeln!(std::io::stderr(), "cards: {did} {RUST} and {DART}")?;
    Ok(())
}

fn formatted(source: &str) -> anyhow::Result<String> {
    let mut rustfmt = Command::new("rustfmt")
        .args(["--edition", "2024", "--config-path"])
        .arg(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("starting rustfmt")?;
    rustfmt
        .stdin
        .take()
        .context("rustfmt's input")?
        .write_all(source.as_bytes())?;
    let done = rustfmt.wait_with_output()?;
    ensure!(done.status.success(), "rustfmt refused the generated card list");
    Ok(String::from_utf8(done.stdout)?)
}

fn object<'a>(value: &'a Value, what: &str) -> anyhow::Result<&'a Map<String, Value>> {
    value.as_object().with_context(|| format!("{what} isn't an object"))
}

fn part<'a>(value: &'a Value, key: &str) -> anyhow::Result<&'a Value> {
    value.get(key).with_context(|| format!("{key} is missing in {value}"))
}

fn cards(list: &Value) -> anyhow::Result<&Map<String, Value>> {
    object(part(list, "cards")?, "cards")
}

fn catalog(list: &Value) -> anyhow::Result<&str> {
    let id = part(list, "catalog")?.as_str().context("catalog isn't text")?;
    let version = id.rsplit('/').next().unwrap_or_default();
    ensure!(version.parse::<u32>().is_ok(), "{id} doesn't end with a version");
    Ok(id)
}

fn number(value: &Value) -> anyhow::Result<String> {
    let number = value.as_f64().with_context(|| format!("{value} isn't a number"))?;
    let plain = format!("{:.1}", number.abs());
    let (whole, rest) = plain.split_once('.').unwrap_or((&plain, "0"));
    let mut grouped = String::new();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at).is_multiple_of(3) {
            grouped.push('_');
        }
        grouped.push(digit);
    }
    Ok(format!("{}{grouped}.{rest}", if number < 0.0 { "-" } else { "" }))
}

fn shape(value: &Value) -> anyhow::Result<String> {
    if value == "flag" {
        return Ok("Shape::Flag".to_owned());
    }
    let whole = |key: &str| {
        let most = value.get(key).and_then(Value::as_u64);
        most.with_context(|| format!("{key} isn't a whole number in {value}"))
    };
    let (kind, given) = object(value, "a field")?.iter().next().context("a field has no kind")?;
    Ok(match kind.as_str() {
        "text" => format!("Shape::Text({})", whole("text")?),
        "names" => format!("Shape::Names({})", whole("names")?),
        "path" => format!("Shape::Path({})", whole("path")?),
        "number" => match given.as_array().map(Vec::as_slice) {
            Some([least, most]) => format!("Shape::Number({}, {})", number(least)?, number(most)?),
            _ => bail!("number needs the least and the most: {value}"),
        },
        "one" => format!("Shape::One(&{given})"),
        "row" => format!("Shape::Row(&[{}])", shapes(given)?),
        "rows" => format!("Shape::Rows({}, &[{}])", whole("rows")?, shapes(part(value, "of")?)?),
        other => bail!("{other} is no kind of field"),
    })
}

fn shapes(fields: &Value) -> anyhow::Result<String> {
    let fields = object(fields, "fields")?.iter();
    let each = fields.map(|(name, field)| Ok(format!("({name:?}, {}),", shape(field)?)));
    each.collect()
}

fn told_by_agent(card: &Value) -> anyhow::Result<bool> {
    let plain = part(card, "plain").context("every card says who writes its plain text")?;
    ensure!(
        part(plain, "says")?
            .as_str()
            .is_some_and(|says| !says.trim().is_empty()),
        "every card says what its plain text holds"
    );
    match part(plain, "by")?.as_str() {
        Some("agent") => Ok(true),
        Some("server") => Ok(false),
        _ => bail!("plain text is written by the server or the agent: {plain}"),
    }
}

fn rust(list: &Value) -> anyhow::Result<String> {
    let (mut lists, mut chosen, mut agent) = (String::new(), String::new(), Vec::new());
    for (name, card) in cards(list)? {
        let own = name.to_uppercase();
        write!(
            lists,
            "const {own}: &[(&str, Shape)] = &[{}];\n\n",
            shapes(part(card, "fields")?)?
        )?;
        write!(chosen, "Kind::{name} => {own},")?;
        if told_by_agent(card)? {
            agent.push(format!("Kind::{name}"));
        }
    }
    ensure!(!agent.is_empty(), "no card leaves its plain text to the agent");
    Ok(format!(
        "use super::check::Shape;
use super::picture::Kind;

pub(super) const CATALOG: &str = {:?};

pub(super) const EVERY: &[(&str, Shape)] = &[{}];

{lists}pub(super) const fn fields(kind: Kind) -> &'static [(&'static str, Shape)] {{ match kind {{ {chosen} }} }}

pub(super) const fn told_by_agent(kind: Kind) -> bool {{ matches!(kind, {}) }}
",
        catalog(list)?,
        shapes(part(list, "every")?)?,
        agent.join(" | "),
    ))
}

fn dart(list: &Value) -> anyhow::Result<String> {
    let mut out = format!(
        "library;\n\nconst stageCatalogId = '{}';\n\nconst stageProps = <String, List<String>>{{\n",
        catalog(list)?
    );
    for (name, card) in cards(list)? {
        writeln!(out, "  '{name}': [")?;
        for field in object(part(card, "fields")?, "fields")?.keys() {
            writeln!(out, "    '{field}',")?;
        }
        out.push_str("  ],\n");
    }
    out.push_str("};\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn list() -> Value {
        json!({"catalog": "https://wordperch.app/a2ui/stage/1", "every": {"ask": {"row": {"text": {"text": 9}}}},
            "cards": {"Count": {"plain": {"by": "agent", "says": "How many."},
                "fields": {"start": {"number": [-1e6, 0.5]}, "hidden": "flag"}}}})
    }

    #[test]
    fn a_changed_field_changes_what_both_sides_know() {
        let (before, mut after) = (list(), list());
        after["cards"]["Count"]["fields"]["kept"] = json!({"number": [0, 1]});
        assert!(!rust(&before).unwrap().contains("kept") && !dart(&before).unwrap().contains("kept"));
        assert!(rust(&after).unwrap().contains(r#"("kept", Shape::Number(0.0, 1.0))"#));
        assert!(dart(&after).unwrap().contains("    'kept',\n"));
    }

    #[test]
    fn a_changed_limit_changes_the_check() {
        let source = rust(&list()).unwrap();
        assert!(
            source.contains(r#"("start", Shape::Number(-1_000_000.0, 0.5))"#),
            "{source}"
        );
        let mut wider = list();
        wider["every"]["ask"]["row"]["text"] = json!({"text": 10});
        assert_ne!(rust(&wider).unwrap(), source);
    }

    #[test]
    fn a_card_without_plain_text_a_version_or_a_known_kind_of_field_is_refused() {
        let mut silent = list();
        silent["cards"]["Count"].as_object_mut().unwrap().remove("plain");
        assert!(rust(&silent).is_err());
        let mut unversioned = list();
        unversioned["catalog"] = json!("https://wordperch.app/a2ui/stage");
        assert!(dart(&unversioned).is_err());
        let mut strange = list();
        strange["cards"]["Count"]["fields"]["start"] = json!({"picture": 1});
        assert!(rust(&strange).is_err());
    }
}
