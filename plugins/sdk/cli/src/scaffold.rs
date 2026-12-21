use std::fs;
use std::path::{Component, Path, PathBuf};

mod sdk;
mod template;
mod workspace;

pub use template::{Kind, kinds};

use template::{Form, Tokens};

const RESERVED: [&str; 9] = [
    "std",
    "core",
    "alloc",
    "test",
    "proc-macro",
    "build",
    "deps",
    "examples",
    "incremental",
];

#[derive(Clone, Debug)]
pub enum Place {
    Alone {
        into: PathBuf,
        sdk: Option<String>,
    },
    Workspace {
        root: PathBuf,
        into: PathBuf,
        register: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Order {
    pub kind: String,
    pub name: String,
    pub label: Option<String>,
    pub place: Place,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub folder: PathBuf,
    pub next: String,
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

fn check_name(name: &str) -> Result<(), String> {
    let spelled = name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let starts = name.starts_with(|c: char| c.is_ascii_lowercase());
    if !spelled || !starts || !(2..=40).contains(&name.len()) || name.ends_with('-') || name.contains("--") {
        return Err(format!(
            "'{name}' is not a plugin id: use 2 to 40 lowercase letters, digits and single dashes, starting with a letter"
        ));
    }
    if RESERVED.contains(&name) || name.starts_with("wordperch-") {
        return Err(format!(
            "'{name}' is a name Cargo or WordPerch's own crates use; choose another"
        ));
    }
    Ok(())
}

fn check_label(label: &str) -> Result<(), String> {
    let refused = |c: char| c.is_control() || matches!(c, '"' | '\\' | '`' | '{' | '}');
    if !(1..=40).contains(&label.chars().count()) || label.contains(refused) {
        return Err(
            "the label must be 1 to 40 characters, without quotes, backslashes, braces or control characters".into(),
        );
    }
    Ok(())
}

fn inside_plugins(into: &Path) -> Result<Vec<String>, String> {
    let mut parts = Vec::new();
    for part in into.components() {
        match part {
            Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::ParentDir => {
                return Err("--into must be a folder inside the repository, such as plugins or plugins/samples".into());
            }
        }
    }
    if parts.first().is_none_or(|first| first != "plugins") {
        return Err("plugins live under plugins/, in the plugins' own Cargo workspace, apart from the server's".into());
    }
    Ok(parts)
}

fn write(folder: &Path, files: &[(String, String)]) -> Result<(), String> {
    for (name, text) in files {
        let path = folder.join(name);
        let parent = path.parent().unwrap_or(folder);
        fs::create_dir_all(parent)
            .and_then(|()| fs::write(&path, text))
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}

pub fn make(order: &Order) -> Result<Made, String> {
    let known = kinds()?;
    let kind = known.iter().find(|kind| kind.name == order.kind).ok_or_else(|| {
        let names: Vec<_> = known.iter().map(|kind| kind.name.as_str()).collect();
        format!(
            "there is no '{}' plugin; the kinds are {}",
            order.kind,
            names.join(", ")
        )
    })?;
    check_name(&order.name)?;
    let words: Vec<String> = order.name.split('-').map(capitalised).collect();
    let label = order.label.clone().unwrap_or_else(|| words.join(" "));
    check_label(&label)?;
    let tokens = |folder: &str, package: String| Tokens {
        name: order.name.clone(),
        type_name: words.concat(),
        label: label.clone(),
        folder: folder.to_owned(),
        package,
    };
    let taken = |folder: &Path| {
        if folder.exists() {
            Err(format!("{} already exists; choose another name", folder.display()))
        } else {
            Ok(())
        }
    };
    match &order.place {
        Place::Alone { into, sdk } => {
            let folder = into.join(&order.name);
            taken(&folder)?;
            let patch = sdk
                .as_deref()
                .map_or(Ok(String::new()), |from| sdk::patch(kind, from))?;
            let package = format!("target/wordperch/{}.wasm", order.name);
            write(
                &folder,
                &template::fill(kind, &Form::Standalone { patch }, &tokens(".", package))?,
            )?;
            Ok(Made {
                next: format!(
                    "read {}/AGENTS.md, then run `wordperch-plugin test` in that folder",
                    folder.display()
                ),
                folder,
            })
        }
        Place::Workspace { root, into, register } => {
            let mut parts = inside_plugins(into)?;
            parts.push(order.name.clone());
            let shown = parts.join("/");
            let folder = root.join(&shown);
            taken(&folder)?;
            let member = parts.get(1..).unwrap_or_default().join("/");
            let joined = if *register {
                workspace::joined(root, &member)?
            } else {
                None
            };
            let package = format!("{shown}/{}.wasm", order.name);
            let up = "../".repeat(parts.len() - 1);
            write(
                &folder,
                &template::fill(kind, &Form::Workspace { up }, &tokens(&shown, package))?,
            )?;
            if let Some(text) = joined {
                write(root, &[(workspace::MANIFEST.to_owned(), text)])?;
            }
            Ok(Made {
                next: format!(
                    "read {shown}/AGENTS.md, then run tools/dev/cargo test --manifest-path plugins/Cargo.toml --package {}",
                    order.name
                ),
                folder: PathBuf::from(shown),
            })
        }
    }
}
