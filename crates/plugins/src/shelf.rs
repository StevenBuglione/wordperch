use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use wordperch_contract::types::MarketplaceCategory;
use wordperch_core::language::Language;
use wordperch_plugins_api::market::ShelfSource;
use wordperch_plugins_api::registry::Failure;

use crate::host::Called;
use crate::manifest::Manifest;
use crate::{package, reviewed};

mod spanish;
mod used;

pub const FOLDER_ENV: &str = "WORDPERCH_SHELF_DIR";
pub const TURNED_ON_ENV: &str = "WORDPERCH_SHELF_ENABLED";
pub const CATALOG_FILE: &str = "shelf.json";
pub const BLOCKED_FILE: &str = "blocked.json";
const BLOCKED_SIGNATURE: &str = "blocked.json.sigstore";
const BLOCKED_BUILD: &str = include_str!("../../../plugins/shelf/blocked.json");
const CATALOG_BUILD: &str = include_str!("../../../plugins/shelf/shelf.json");
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub file: String,
    pub category: MarketplaceCategory,
    pub icon: String,
    pub name: String,
    pub summary: String,
    pub gets: Vec<String>,
    pub know: Vec<String>,
    pub sees: Vec<String>,
    #[serde(default)]
    pub off_by_default: bool,
}

#[must_use]
pub fn said(text: String, language: Language) -> String {
    match language {
        Language::English => text,
        Language::Spanish => spanish::said_or_kept(text),
    }
}

impl Entry {
    #[must_use]
    pub fn in_language(self, language: Language) -> Self {
        let all = |texts: Vec<String>| texts.into_iter().map(spanish::said_or_kept).collect();
        match language {
            Language::English => self,
            Language::Spanish => Self {
                summary: spanish::said_or_kept(self.summary),
                gets: all(self.gets),
                know: all(self.know),
                sees: all(self.sees),
                ..self
            },
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    format: u32,
    items: Vec<Entry>,
}

#[derive(Debug, Clone)]
pub struct Shelved {
    pub entry: Entry,
    pub manifest: Manifest,
    pub sha256: String,
    pub bytes: Arc<[u8]>,
}

impl Shelved {
    pub fn connects(&self) -> Option<&str> {
        let spec = self.manifest.harness.as_ref()?;
        spec.supply.is_none().then_some(spec.program.as_str())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Shelf {
    folder: Option<PathBuf>,
    turned_on: BTreeSet<String>,
    vouched: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Blocked {
    pub body: Vec<u8>,
    pub signature: Option<Vec<u8>>,
    pub build: bool,
}

pub fn source(var: &impl Fn(&str) -> Option<String>) -> ShelfSource {
    let beside = || {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.parent()?.join("share/wordperch/shelf"))
    };
    let turned_on = var(TURNED_ON_ENV).unwrap_or_default();
    ShelfSource {
        folder: var(FOLDER_ENV).map(PathBuf::from).or_else(beside),
        turned_on: turned_on
            .split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}

fn build() -> Vec<Entry> {
    serde_json::from_str::<Catalog>(CATALOG_BUILD).map_or_else(|_| Vec::new(), |catalog| catalog.items)
}

pub(crate) fn known(id: &str) -> Option<Entry> {
    build().into_iter().find(|entry| entry.id == id)
}

impl From<ShelfSource> for Shelf {
    fn from(source: ShelfSource) -> Self {
        Self::new(source.folder, &source.turned_on)
    }
}

impl Shelf {
    pub fn new(folder: Option<PathBuf>, turned_on: &[String]) -> Self {
        Self {
            folder,
            turned_on: turned_on.iter().cloned().collect(),
            vouched: BTreeSet::new(),
        }
    }

    #[doc(hidden)]
    #[must_use]
    pub fn vouching_for_tests(mut self, digests: &[String]) -> Self {
        self.vouched = digests.iter().cloned().collect();
        self
    }

    fn catalog(&self) -> Result<(&Path, Catalog), String> {
        let folder = self.folder.as_deref().ok_or("no folder is set")?;
        let text = std::fs::read(folder.join(CATALOG_FILE)).map_err(|error| error.to_string())?;
        let catalog: Catalog = serde_json::from_slice(&text).map_err(|error| error.to_string())?;
        if catalog.format != FORMAT {
            return Err(format!("format {} isn't known", catalog.format));
        }
        Ok((folder, catalog))
    }

    fn read(&self, folder: &Path, entry: Entry) -> Result<Shelved, String> {
        let name = Path::new(&entry.file);
        if name.file_name() != Some(name.as_os_str()) {
            return Err("its file isn't on the shelf".into());
        }
        let bytes = std::fs::read(folder.join(name)).map_err(|error| error.to_string())?;
        let sha256 = package::sha256(&bytes);
        if !reviewed::shipped(&sha256) && !self.vouched.contains(&sha256) {
            return Err("its package isn't one this build reviewed".into());
        }
        let manifest = package::manifest(&bytes).map_err(|problem| problem.0)?;
        if manifest.id != entry.id {
            return Err(format!("its package is {}", manifest.id));
        }
        Ok(Shelved {
            entry,
            manifest,
            sha256,
            bytes: bytes.into(),
        })
    }

    pub fn packages(&self) -> Result<Vec<Shelved>, String> {
        let (folder, catalog) = self.catalog()?;
        let offered = catalog.items.into_iter().filter(|entry| self.offers(entry));
        Ok(offered
            .filter_map(|entry| {
                let id = entry.id.clone();
                match self.read(folder, entry) {
                    Ok(shelved) => Some(shelved),
                    Err(why) => {
                        tracing::warn!(id, why, "a plugin on the shelf was left out");
                        None
                    }
                }
            })
            .collect())
    }

    fn offers(&self, entry: &Entry) -> bool {
        !entry.off_by_default || self.turned_on.contains(&entry.id)
    }

    pub fn complete(&self) -> Result<usize, String> {
        let (folder, catalog) = self.catalog()?;
        for wanted in build() {
            if !catalog.items.iter().any(|entry| entry.id == wanted.id) {
                return Err(format!("{} isn't there", wanted.name));
            }
        }
        let count = catalog.items.len();
        for entry in catalog.items {
            let name = entry.name.clone();
            self.read(folder, entry).map_err(|why| format!("{name}: {why}"))?;
        }
        Ok(count)
    }

    pub(crate) fn holds(&self, id: &str) -> bool {
        let found = self.entry(id).zip(self.folder.as_deref());
        found.is_some_and(|(entry, folder)| self.offers(&entry) && folder.join(entry.file).is_file())
    }

    pub fn entry(&self, id: &str) -> Option<Entry> {
        let (_, catalog) = self.catalog().ok()?;
        catalog.items.into_iter().find(|entry| entry.id == id)
    }

    pub(crate) fn called(&self) -> HashMap<String, Called> {
        let items = self.catalog().map_or_else(|_| Vec::new(), |(_, catalog)| catalog.items);
        items
            .into_iter()
            .map(|entry| {
                let (name, summary) = (entry.name, entry.summary);
                (entry.id, Called { name, summary })
            })
            .collect()
    }

    pub fn package(&self, id: &str) -> Result<Shelved, Failure> {
        let missing = |detail: &str| Failure::new("item_not_found", 404, detail);
        self.packages()
            .map_err(|why| {
                tracing::warn!(why, "the plugin shelf couldn't be read");
                missing("The plugins that ship with WordPerch couldn't be read on this server.")
            })?
            .into_iter()
            .find(|shelved| shelved.entry.id == id)
            .ok_or_else(|| missing("That plugin isn't available."))
    }

    pub(crate) fn blocked(&self) -> Option<Blocked> {
        let folder = self.folder.as_deref()?;
        let body = std::fs::read(folder.join(BLOCKED_FILE)).ok()?;
        Some(Blocked {
            build: body == BLOCKED_BUILD.as_bytes(),
            signature: std::fs::read(folder.join(BLOCKED_SIGNATURE)).ok(),
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins")
            .join("shelf")
    }

    fn copied() -> tempfile::TempDir {
        let copy = tempfile::tempdir().unwrap();
        for file in std::fs::read_dir(repository()).unwrap() {
            let file = file.unwrap();
            std::fs::copy(file.path(), copy.path().join(file.file_name())).unwrap();
        }
        copy
    }

    fn catalogued(folder: &Path) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(folder.join(CATALOG_FILE)).unwrap()).unwrap()
    }

    #[test]
    fn everything_on_the_shelf_is_reviewed_and_says_who_it_is() {
        let trial = "wordperch-antigravity";
        assert!(
            Shelf::new(Some(repository()), &[]).package(trial).is_err(),
            "off by default"
        );
        let shelf = Shelf::new(Some(repository()), &[trial.to_owned()]);
        let packages = shelf.packages().unwrap();
        let written = catalogued(&repository())["items"].as_array().unwrap().len();
        assert_eq!(packages.len(), written);
        for shelved in &packages {
            assert_eq!(shelved.entry.id, shelved.manifest.id);
            assert_ne!(shelved.entry.gets.len(), 0, "{}", shelved.entry.id);
            assert_ne!(shelved.entry.sees.len(), 0, "{}", shelved.entry.id);
        }
        let programs: Vec<&str> = packages.iter().filter_map(Shelved::connects).collect();
        assert_eq!(
            programs,
            ["codex", "claude", "opencode"],
            "one with its own program has no recipe here"
        );
        assert!(shelf.blocked().is_some_and(|blocked| blocked.build));
    }

    #[test]
    fn a_changed_or_missing_package_is_left_out_and_the_rest_stay() {
        let copy = copied();
        let changed = copy.path().join("wordperch-claude.wasm");
        let mut bytes = std::fs::read(&changed).unwrap();
        bytes.push(0);
        std::fs::write(&changed, bytes).unwrap();
        std::fs::remove_file(copy.path().join("openlibrary.wasm")).unwrap();
        let shelf = Shelf::new(Some(copy.path().to_owned()), &[]);
        let ids: Vec<String> = shelf.packages().unwrap().into_iter().map(|one| one.entry.id).collect();
        let rest = [
            "wordperch-codex",
            "wordperch-opencode",
            "wordperch-stump",
            "wikipedia",
            "wordperch-music-files",
            "wordperch-video-files",
            "wordperch-kavita",
            "s3-storage",
            "wordperch-realtime",
        ];
        assert_eq!(ids, rest);
        assert_eq!(shelf.package("wordperch-claude").unwrap_err().code, "item_not_found");
    }

    #[test]
    fn a_catalog_cant_name_a_file_outside_the_shelf_or_pass_one_plugin_off_as_another() {
        let copy = copied();
        let mut catalog = catalogued(copy.path());
        catalog["items"][0]["file"] = "../shelf/wordperch-codex.wasm".into();
        catalog["items"][1]["file"] = "wordperch-opencode.wasm".into();
        std::fs::write(copy.path().join(CATALOG_FILE), catalog.to_string()).unwrap();
        let shelf = Shelf::new(Some(copy.path().to_owned()), &[]);
        assert!(shelf.package("wordperch-codex").is_err());
        assert!(shelf.package("wordperch-claude").is_err());
        assert!(shelf.package("wordperch-opencode").is_ok());
    }

    #[test]
    fn an_item_off_by_default_waits_for_the_operator() {
        let copy = copied();
        let mut catalog = catalogued(copy.path());
        catalog["items"][1]["offByDefault"] = true.into();
        std::fs::write(copy.path().join(CATALOG_FILE), catalog.to_string()).unwrap();
        let folder = Some(copy.path().to_owned());
        assert!(Shelf::new(folder.clone(), &[]).package("wordperch-claude").is_err());
        assert!(
            Shelf::new(folder, &["wordperch-claude".to_owned()])
                .package("wordperch-claude")
                .is_ok()
        );
    }

    #[test]
    fn a_release_needs_every_plugin_this_build_knows() {
        let whole = |folder: &Path| Shelf::new(Some(folder.to_owned()), &[]).complete();
        assert_eq!(whole(&repository()).unwrap(), build().len());
        assert!(whole(Path::new("/nowhere/shelf")).is_err());
        let copy = copied();
        std::fs::write(copy.path().join("wordperch-kavita.wasm"), b"").unwrap();
        assert!(whole(copy.path()).unwrap_err().starts_with("Kavita: "));
        std::fs::remove_file(copy.path().join("wordperch-kavita.wasm")).unwrap();
        assert!(whole(copy.path()).unwrap_err().starts_with("Kavita: "));
        let mut catalog = catalogued(copy.path());
        catalog["items"]
            .as_array_mut()
            .unwrap()
            .retain(|item| item["id"] != "wordperch-kavita");
        std::fs::write(copy.path().join(CATALOG_FILE), catalog.to_string()).unwrap();
        assert_eq!(whole(copy.path()).unwrap_err(), "Kavita isn't there");
    }

    #[test]
    fn a_missing_shelf_is_a_problem_not_an_empty_shelf() {
        assert!(Shelf::new(None, &[]).packages().is_err());
        assert!(Shelf::new(Some("/nowhere/shelf".into()), &[]).packages().is_err());
    }
}
