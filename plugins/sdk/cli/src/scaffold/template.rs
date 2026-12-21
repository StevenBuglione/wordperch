use serde::Deserialize;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/templates.rs"));
}

const PLUGINS: &str = include_str!("../../embedded/plugins.toml");
const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");
const SHARED: &str = "shared";
const LIBRARY_SDK: &str = "wordperch-plugin-library";

#[derive(Clone, Debug, Deserialize)]
pub struct Kind {
    #[serde(skip)]
    pub name: String,
    pub title: String,
    pub about: String,
    pub sdk: String,
    pub dependencies: Vec<String>,
}

pub(super) enum Form {
    Workspace { up: String },
    Standalone { patch: String },
}

pub(super) struct Tokens {
    pub(super) name: String,
    pub(super) type_name: String,
    pub(super) label: String,
    pub(super) folder: String,
    pub(super) package: String,
}

pub fn kinds() -> Result<Vec<Kind>, String> {
    embedded::FILES
        .iter()
        .filter_map(|(path, text)| Some((path.strip_suffix("/kind.json")?, text)))
        .map(|(name, text)| {
            let kind: Kind = serde_json::from_str(text).map_err(|error| format!("{name}/kind.json: {error}"))?;
            Ok(Kind {
                name: name.to_owned(),
                ..kind
            })
        })
        .collect()
}

fn shared(name: &str) -> Option<&'static str> {
    let path = format!("{SHARED}/{name}");
    embedded::FILES
        .iter()
        .find(|(file, _)| *file == path)
        .map(|(_, text)| *text)
}

fn section(header: &str) -> Result<String, String> {
    let mut lines = PLUGINS.lines().skip_while(|line| *line != header);
    lines
        .next()
        .ok_or_else(|| format!("the plugins' Cargo.toml has no {header} section"))?;
    let body: Vec<&str> = lines
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    Ok(format!("{}\n{}", header.replace("[workspace.", "["), body.join("\n")))
}

fn version_of(dependency: &str) -> Result<&'static str, String> {
    let mut lines = PLUGINS.lines();
    let line = lines.find(|line| {
        line.strip_prefix(dependency)
            .is_some_and(|rest| rest.starts_with(" = "))
    });
    line.ok_or_else(|| format!("the plugins' Cargo.toml has no {dependency} dependency"))
}

impl Form {
    const fn name(&self) -> &'static str {
        match self {
            Self::Workspace { .. } => "workspace",
            Self::Standalone { .. } => "standalone",
        }
    }

    fn dependencies(&self, kind: &Kind) -> Result<String, String> {
        let names = std::iter::once(&kind.sdk).chain(&kind.dependencies);
        let lines: Result<Vec<String>, String> = names
            .map(|name| match self {
                Self::Workspace { up } if name == LIBRARY_SDK => {
                    Ok(format!("{name} = {{ path = \"{up}sdk/library\" }}"))
                }
                Self::Workspace { .. } => Ok(format!("{name}.workspace = true")),
                Self::Standalone { .. } if *name == kind.sdk => Ok(format!("{name} = \"{SDK_VERSION}\"")),
                Self::Standalone { .. } => version_of(name).map(str::to_owned),
            })
            .collect();
        Ok(lines?.join("\n"))
    }

    fn part(&self, kind: &Kind, name: &str) -> Result<String, String> {
        match (name, self) {
            ("dependencies", _) => self.dependencies(kind),
            ("profile", _) => section("[profile.release]"),
            ("lints", _) => Ok(format!(
                "{}\n\n{}",
                section("[workspace.lints.rust]")?,
                section("[workspace.lints.clippy]")?
            )),
            ("patch", Self::Standalone { patch }) => Ok(patch.clone()),
            _ => shared(&format!("{name}.md"))
                .or_else(|| shared(&format!("{name}.{}.md", self.name())))
                .map(|text| text.trim_end().to_owned())
                .ok_or_else(|| format!("no template part is named {name}")),
        }
    }

    fn with_parts(&self, kind: &Kind, text: &str) -> Result<String, String> {
        let mut out = String::with_capacity(text.len());
        for line in text.lines() {
            let part = line.strip_prefix("{{").and_then(|rest| rest.strip_suffix("}}"));
            match part {
                Some(name) => out.push_str(&self.part(kind, name)?),
                None => out.push_str(line),
            }
            out.push('\n');
        }
        Ok(format!("{}\n", out.trim_end()))
    }

    fn shared_files(&self) -> Vec<(&'static str, String)> {
        let manifest = ("Cargo.toml", format!("Cargo.{}.toml", self.name()));
        let same = |name: &'static str| (name, name.to_owned());
        match self {
            Self::Workspace { .. } => vec![manifest],
            Self::Standalone { .. } => vec![
                manifest,
                same("clippy.toml"),
                same("rustfmt.toml"),
                same("rust-toolchain.toml"),
                (".gitignore", "gitignore".to_owned()),
            ],
        }
    }
}

impl Tokens {
    fn fill(&self, kind: &Kind, text: &str) -> String {
        [
            ("__name__", &self.name),
            ("__Name__", &self.type_name),
            ("__label__", &self.label),
            ("__folder__", &self.folder),
            ("__package__", &self.package),
            ("__title__", &kind.title),
            ("__sdk__", &kind.sdk),
        ]
        .into_iter()
        .fold(text.to_owned(), |text, (token, value)| text.replace(token, value))
    }
}

fn unfilled(text: &str) -> bool {
    let mut pieces = text.split("__").skip(1);
    pieces.any(|piece| !piece.is_empty() && piece.bytes().all(|b| b.is_ascii_alphabetic()))
        && text.split("__").count() > 2
}

pub(super) fn fill(kind: &Kind, form: &Form, tokens: &Tokens) -> Result<Vec<(String, String)>, String> {
    let own = embedded::FILES.iter().filter_map(|(path, text)| {
        let name = path.strip_prefix(kind.name.as_str())?.strip_prefix('/')?;
        (name != "kind.json").then_some((name, *text))
    });
    let mut files: Vec<(&str, &str)> = own.collect();
    for (name, source) in form.shared_files() {
        files.push((
            name,
            shared(&source).ok_or_else(|| format!("the template {source} is missing"))?,
        ));
    }
    files
        .into_iter()
        .map(|(name, text)| {
            let guide = matches!(name, "AGENTS.md" | "Cargo.toml");
            let text = if guide {
                form.with_parts(kind, text)?
            } else {
                text.to_owned()
            };
            let text = tokens.fill(kind, &text);
            if unfilled(&text) {
                return Err(format!("a template token was left unfilled in {name}"));
            }
            Ok((name.to_owned(), text))
        })
        .collect()
}
