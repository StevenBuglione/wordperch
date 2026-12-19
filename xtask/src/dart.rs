mod calls;
mod class;
mod kinds;
mod models;
mod names;
mod operations;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;

use anyhow::{Context, bail};
use serde_json::{Map, Value};

use crate::contract::{CONTRACT, root};
use calls::calls;
use models::{Models, Variant};
use names::class_name;
use operations::operations;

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
    writeln!(
        std::io::stderr(),
        "dart: {} {} libraries in {OUT}",
        if check { "checked" } else { "wrote" },
        files.len()
    )?;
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
                parent: models
                    .names
                    .get(name)
                    .cloned()
                    .with_context(|| format!("unknown schema {name}"))?,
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

fn each_operation(contract: &Value) -> Vec<(&str, &str, &Value)> {
    contract
        .get("paths")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(path, item)| Some((path.as_str(), item.as_object()?)))
        .flat_map(|(path, item)| {
            item.iter()
                .filter(|(method, _)| *method != "parameters")
                .map(move |(method, op)| (path, method.as_str(), op))
        })
        .collect()
}
