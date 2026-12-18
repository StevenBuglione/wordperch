//! Finds the SQL in the workspace's shipped Rust sources: each file is read with `syn` on a worker thread
//! ([`Finder`]), and the statements made of constants are completed once every file is read. Test code
//! (`#[cfg(test)]`, `#[test]` functions, test modules in their own files) and the test kit are left out: their tests
//! run them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::Context;
use syn::Attribute;
use syn::visit::Visit;

use super::finder::Finder;
use super::template::Piece;

/// Where a piece of SQL was found: the file relative to the workspace root, its line, and the function around it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Site {
    pub file: String,
    pub line: usize,
    pub function: String,
}

/// A statement written out in the source, to prepare.
#[derive(Debug, Clone)]
pub(crate) struct Statement {
    pub site: Site,
    pub sql: String,
    /// Passed to `execute_batch`, or found outside a statement-taking call: each of its statements is prepared in
    /// turn. Otherwise it must be one statement, as rusqlite's `prepare` requires.
    pub batch: bool,
}

/// A statement-taking call whose statement is built at run time (or isn't a literal or constant).
#[derive(Debug, Clone)]
pub(crate) struct Dynamic {
    pub site: Site,
    pub method: String,
    pub argument: String,
}

#[derive(Debug, Default)]
pub(crate) struct Found {
    pub statements: Vec<Statement>,
    pub dynamic: Vec<Dynamic>,
    pub files: usize,
}

/// A call's statement made of constants: resolved once every file is read. One variant for each text its local
/// variables may hold.
pub(super) struct Pending {
    pub site: Site,
    pub variants: Vec<Vec<Piece>>,
    pub batch: bool,
    pub method: String,
    pub argument: String,
    /// Found outside a statement-taking call: not knowing every piece only means it isn't checked.
    pub quiet: bool,
}

/// What some files hold, merged and resolved once every file is read.
#[derive(Default)]
pub(super) struct Part {
    pub found: Found,
    /// Each constant's text, with the file that has it.
    pub constants: BTreeMap<String, Vec<(String, String)>>,
    pub pending: Vec<Pending>,
}

impl Part {
    fn merge(&mut self, other: Part) {
        self.found.statements.extend(other.found.statements);
        self.found.dynamic.extend(other.found.dynamic);
        self.found.files += other.found.files;
        for (name, texts) in other.constants {
            self.constants.entry(name).or_default().extend(texts);
        }
        self.pending.extend(other.pending);
    }

    /// A call's statement made of constants becomes their text, prepared at the call, once for each variant.
    pub(super) fn resolve(&mut self) {
        for Pending {
            site,
            variants,
            batch,
            method,
            argument,
            quiet,
        } in std::mem::take(&mut self.pending)
        {
            let texts: Option<BTreeSet<String>> = variants
                .iter()
                .map(|pieces| {
                    pieces
                        .iter()
                        .map(|piece| match piece {
                            Piece::Text(text) => Some(text.as_str()),
                            Piece::Constant { name, module } => self.constant(name, module.as_deref(), &site.file),
                            Piece::Local(_) => None,
                        })
                        .collect::<Option<String>>()
                })
                .collect();
            match texts {
                Some(texts) => self.found.statements.extend(texts.into_iter().map(|sql| Statement {
                    site: site.clone(),
                    sql,
                    batch,
                })),
                None if quiet => {}
                None => self.found.dynamic.push(Dynamic { site, method, argument }),
            }
        }
    }

    /// The text of the constant `name`: in the file of `module` if a path names one, else the one in `file`, else
    /// the only one of that name.
    fn constant(&self, name: &str, module: Option<&str>, file: &str) -> Option<&str> {
        let all = self.constants.get(name)?;
        let in_module = |f: &str| {
            let path = Path::new(f);
            let stem = path.file_stem().and_then(|s| s.to_str());
            let folder = path.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str());
            module.is_some_and(|m| stem == Some(m) || (stem == Some("mod") && folder == Some(m)))
        };
        let pick = |keep: &dyn Fn(&str) -> bool| -> Vec<&str> {
            all.iter()
                .filter(|(f, _)| keep(f))
                .map(|(_, text)| text.as_str())
                .collect()
        };
        [pick(&in_module), pick(&|f| f == file), pick(&|_| true)]
            .into_iter()
            .find(|found| !found.is_empty())
            .and_then(|found| match found.as_slice() {
                [text] => Some(*text),
                _ => None,
            })
    }
}

/// Crates left out: the test kit's code runs only in tests, which run its statements.
const TEST_SUPPORT: &[&str] = &["wordperch-testkit"];

/// Reads every `crates/*/src/**/*.rs` file under `root`, but the test kit's.
pub(crate) fn scan(root: &Path) -> anyhow::Result<Found> {
    let mut files = Vec::new();
    for krate in std::fs::read_dir(root.join("crates"))? {
        let krate = krate?.path();
        let src = krate.join("src");
        if src.is_dir() && !krate.file_name().is_some_and(|n| TEST_SUPPORT.iter().any(|t| n == *t)) {
            sources(&src, &mut files)?;
        }
    }
    files.sort();
    // Each worker takes the next file; spans (and so lines) are only read on the thread that parsed them.
    let next = Mutex::new(files.iter());
    let workers = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let read: Vec<anyhow::Result<Vec<Read>>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers).map(|_| scope.spawn(|| worker(root, &next))).collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a worker panicked"))))
            .collect()
    });
    let mut read: Vec<Read> = read
        .into_iter()
        .collect::<anyhow::Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    read.sort_by(|a, b| a.path.cmp(&b.path));
    let tests: BTreeSet<PathBuf> = read.iter().flat_map(|r| r.tests.iter().cloned()).collect();
    let mut all = Part::default();
    for file in read {
        let path = &file.path;
        if !tests
            .iter()
            .any(|test| path.starts_with(test) || path.with_extension("") == *test)
        {
            all.merge(file.part);
        }
    }
    all.resolve();
    Ok(all.found)
}

/// One file read: what it found, and the test modules it declares.
struct Read {
    path: PathBuf,
    part: Part,
    tests: BTreeSet<PathBuf>,
}

fn worker(root: &Path, next: &Mutex<std::slice::Iter<'_, PathBuf>>) -> anyhow::Result<Vec<Read>> {
    let mut read = Vec::new();
    loop {
        let Some(path) = next.lock().map_err(|_| anyhow::anyhow!("a worker panicked"))?.next() else {
            return Ok(read);
        };
        let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        let file = syn::parse_file(&text).with_context(|| format!("parsing {}", path.display()))?;
        let mut tests = BTreeSet::new();
        test_modules(path, &file.items, &mut tests);
        let mut finder = Finder::new(relative(root, path));
        finder.visit_file(&file);
        finder.part.found.files = 1;
        read.push(Read {
            path: path.clone(),
            part: finder.part,
            tests,
        });
    }
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let path = entry?.path();
        if path.is_dir() {
            sources(&path, found)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// The files (without `.rs`) and folders of `#[cfg(test)] mod name;` declarations in `path`.
fn test_modules(path: &Path, items: &[syn::Item], tests: &mut BTreeSet<PathBuf>) {
    let Some(dir) = path.parent() else { return };
    let owner = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let base = if matches!(owner, "mod" | "lib" | "main") {
        dir.to_path_buf()
    } else {
        dir.join(owner)
    };
    for item in items {
        if let syn::Item::Mod(module) = item
            && module.content.is_none()
            && is_test(&module.attrs)
        {
            tests.insert(base.join(module.ident.to_string()));
        }
    }
}

/// `#[cfg(test)]`, `#[cfg(all(test, …))]`, or a test attribute (`#[test]`, `#[tokio::test]`).
pub(super) fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        let path = attr.path();
        if path.segments.last().is_some_and(|s| s.ident == "test") {
            return true;
        }
        if !path.is_ident("cfg") {
            return false;
        }
        let tokens = attr
            .meta
            .require_list()
            .map_or_else(|_| String::new(), |l| l.tokens.to_string());
        tokens == "test"
            || (tokens.starts_with("all") && tokens.split(|c: char| !c.is_alphanumeric()).any(|w| w == "test"))
    })
}
