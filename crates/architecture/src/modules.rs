use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use syn::ext::IdentExt as _;
use syn::visit::{self, Visit};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Source {
    file: PathBuf,
    children: Option<String>,
}

impl Source {
    const fn beside(file: PathBuf) -> Self {
        Self { file, children: None }
    }
}

struct Declared {
    beside: PathBuf,
    folder: PathBuf,
    children: Option<String>,
    found: Vec<Source>,
}

fn text(value: &syn::Expr) -> Option<String> {
    if let syn::Expr::Lit(literal) = value
        && let syn::Lit::Str(text) = &literal.lit
    {
        return Some(text.value());
    }
    None
}

fn path_of(attributes: &[syn::Attribute]) -> Option<String> {
    let named = attributes
        .iter()
        .filter_map(|attribute| attribute.meta.require_name_value().ok());
    named
        .filter(|named| named.path.is_ident("path"))
        .find_map(|named| text(&named.value))
}

impl Declared {
    fn module(&mut self, name: &str) {
        let folder = self
            .children
            .iter()
            .fold(self.folder.clone(), |folder, own| folder.join(own));
        self.found.push(Source {
            file: folder.join(format!("{name}.rs")),
            children: Some(name.to_owned()),
        });
        self.found.push(Source::beside(folder.join(name).join("mod.rs")));
    }
}

impl<'ast> Visit<'ast> for Declared {
    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        let name = module.ident.unraw().to_string();
        let path = path_of(&module.attrs);
        if module.content.is_none() {
            match path {
                Some(path) => self.found.push(Source::beside(self.folder.join(path))),
                None => self.module(&name),
            }
            return;
        }
        let outside = (self.folder.clone(), self.children.clone());
        let own = self.children.take();
        match path {
            Some(path) => self.folder.push(path),
            None => self.folder.extend(own.into_iter().chain([name])),
        }
        visit::visit_item_mod(self, module);
        (self.folder, self.children) = outside;
    }

    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        if called.path.is_ident("include")
            && let Ok(path) = called.parse_body::<syn::LitStr>()
        {
            self.found.push(Source::beside(self.beside.join(path.value())));
        }
    }
}

fn declared(source: &Source) -> io::Result<Vec<Source>> {
    let named = |problem: &dyn std::fmt::Display| io::Error::other(format!("{}: {problem}", source.file.display()));
    let code = fs::read_to_string(&source.file).map_err(|error| named(&error))?;
    let parsed = syn::parse_file(&code).map_err(|error| named(&error))?;
    let folder = source.file.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut declared = Declared {
        beside: folder.clone(),
        folder,
        children: source.children.clone(),
        found: Vec::new(),
    };
    declared.visit_file(&parsed);
    Ok(declared.found)
}

fn reached(roots: impl IntoIterator<Item = PathBuf>) -> io::Result<BTreeSet<PathBuf>> {
    let mut waiting: Vec<Source> = roots.into_iter().map(Source::beside).collect();
    let mut seen = BTreeSet::new();
    while let Some(mut source) = waiting.pop() {
        if !source.file.is_file() {
            continue;
        }
        source.file = source.file.canonicalize()?;
        if !seen.contains(&source) {
            waiting.extend(declared(&source)?);
            seen.insert(source);
        }
    }
    Ok(seen.into_iter().map(|source| source.file).collect())
}

pub fn outside_every_crate(
    root: &Path,
    files: impl IntoIterator<Item = PathBuf>,
    roots: impl IntoIterator<Item = PathBuf>,
) -> io::Result<Vec<PathBuf>> {
    let reached = reached(roots)?;
    let mut lost = Vec::new();
    for file in files {
        if !reached.contains(&root.join(&file).canonicalize()?) {
            lost.push(file);
        }
    }
    Ok(lost)
}
