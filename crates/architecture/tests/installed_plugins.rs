use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;
use wordperch_architecture::{Workspace, tracked_rust_files};

const RULE: &str = "Every plugin is installed from the Plugins page. See docs/v2.0/platform/plugin-kit.md#every-plugin-is-on-the-plugins-page";
const RUNS_PACKAGES: &str = "crates/plugins/src/host/package.rs";
const TOOLING: [&str; 3] = ["crates/architecture/", "crates/conformance/", "crates/testkit/"];
const NOT_PLUGINS: [&str; 7] = [
    "contract-fixtures",
    "draft",
    "fixtures",
    "samples",
    "sdk",
    "shelf",
    "wit",
];
const OPENS: [&str; 7] = [
    "Component::new(",
    "Component::from_file(",
    "Component::from_binary(",
    "Component::deserialize",
    "Module::new(",
    "Module::from_",
    "Module::deserialize",
];

fn ships(path: &str) -> bool {
    path.starts_with("crates/")
        && !TOOLING.iter().any(|tooling| path.starts_with(tooling))
        && !path.contains("/tests/")
        && !path.contains("/benches/")
        && !path.ends_with("/tests.rs")
}

fn literal(argument: &str) -> Option<&str> {
    let inside = argument.trim_start().strip_prefix('"')?;
    let (path, rest) = inside.split_once('"')?;
    rest.trim_start().starts_with([')', ',']).then_some(path)
}

fn embedded(path: &str, source: &str, component: &impl Fn(&Path) -> bool) -> Vec<String> {
    let folder = Path::new(path).parent().unwrap_or(Path::new(""));
    let macros = ["include_bytes!", "include_str!", "include_dir!"];
    let mut found = Vec::new();
    for name in macros {
        for (_, after) in source
            .match_indices(name)
            .map(|(at, _)| source.split_at(at + name.len()))
        {
            let argument = after.trim_start_matches(['(', '[', '{']);
            match literal(argument).filter(|_| name != "include_dir!") {
                Some(file) if component(&folder.join(file)) => found.push(format!("{path} embeds {file}")),
                Some(_) => {}
                None if name == "include_str!" => {}
                None => found.push(format!("{path} embeds a file this check can't name")),
            }
        }
    }
    found
}

fn from_the_repository(path: &str, source: &str) -> Vec<String> {
    let kept = [
        "wit",
        "draft",
        "sdk/",
        "fixtures/SHA256SUMS",
        "shelf/blocked.json",
        "shelf/shelf.json",
    ];
    source
        .split('"')
        .filter_map(|text| text.split_once("../plugins"))
        .map(|(_, file)| file.trim_start_matches('/'))
        .filter(|file| {
            !kept.iter().any(|kept| file.starts_with(kept)) || Path::new(file).extension() == Some("wasm".as_ref())
        })
        .map(|file| format!("{path} reads plugins/{file}"))
        .collect()
}

fn opened_elsewhere(path: &str, source: &str) -> Vec<String> {
    if path == RUNS_PACKAGES {
        return Vec::new();
    }
    let found = OPENS.iter().filter(|call| source.contains(*call));
    found.map(|call| format!("{path} calls {call}")).collect()
}

fn hidden(path: &str, source: &str, component: &impl Fn(&Path) -> bool) -> Vec<String> {
    [
        embedded(path, source, component),
        from_the_repository(path, source),
        opened_elsewhere(path, source),
    ]
    .concat()
}

fn is_component(root: &Path, file: &Path) -> bool {
    std::fs::read(root.join(file)).is_ok_and(|bytes| bytes.starts_with(b"\0asm"))
}

fn shipped_part(source: &str) -> &str {
    source
        .match_indices("\n#[cfg(test)]\n")
        .find(|(at, mark)| {
            let mut after = source.split_at(at + mark.len()).1.lines();
            let next = after.find(|line| !line.starts_with("#["));
            next.is_some_and(|line| line.ends_with("mod tests {"))
        })
        .map_or(source, |(at, _)| source.split_at(at).0)
}

#[test]
fn the_server_carries_no_plugin_and_opens_only_installed_ones() {
    let root = Workspace::load().expect("cargo metadata").root;
    let sources: Vec<String> = tracked_rust_files(&root)
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .filter(|path| ships(path))
        .collect();
    assert!(
        sources.iter().any(|path| path == RUNS_PACKAGES),
        "{RUNS_PACKAGES} moved"
    );
    let found: Vec<String> = sources
        .iter()
        .flat_map(|path| {
            let source = std::fs::read_to_string(root.join(path)).expect("a source file");
            hidden(path, shipped_part(&source), &|file| is_component(&root, file))
        })
        .collect();
    assert!(found.is_empty(), "{RULE}\n{found:#?}");
}

#[test]
fn a_package_built_into_the_server_is_found() {
    let root = Workspace::load().expect("cargo metadata").root;
    let component = |file: &Path| is_component(&root, file);
    let host = "crates/plugins/src/host/storages.rs";
    for planted in [
        r#"const S3: &[u8] = include_bytes!("../../../../plugins/shelf/s3-storage.wasm");"#,
        r#"const S3: &[u8] = include_bytes!( "../../../../plugins/shelf/s3-storage.wasm" );"#,
        r#"const S3: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/kept/s3.bin"));"#,
        r#"static PLUGINS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/kept");"#,
        r#"let bytes = std::fs::read("../../plugins/shelf/wordperch-kavita.wasm");"#,
        r#"let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf");"#,
        r#"let bytes = std::fs::read("../../plugins/draft/wordperch-video-files.wasm");"#,
        "let component = Component::new(&engine, bytes)?;",
        "let component = Component::from_file(&engine, path)?;",
    ] {
        assert!(!hidden(host, planted, &component).is_empty(), "{planted}");
    }
    for allowed in [
        r#"const BUILDS: &str = include_str!("../../../../plugins/fixtures/SHA256SUMS");"#,
        r#"path: "../../plugins/wit","#,
        r#"path: "../../plugins/draft","#,
        r#"#[path = "../../../../plugins/sdk/rust/src/manifest/music.rs"]"#,
        r#"self.directory.join(format!("{id}.wasm"))"#,
    ] {
        assert_eq!(hidden(host, allowed, &component), Vec::<String>::new());
    }
    assert!(ships("crates/plugins/src/host.rs") && ships("crates/server/build.rs"));
    let tested = "fn a() {}\n#[cfg(test)]\n#[expect(lint)]\npub(super) mod tests {\n    fn b() {}\n}\n";
    assert_eq!(shipped_part(tested), "fn a() {}");
    assert_eq!(
        shipped_part("#[cfg(test)]\nmod tests;\nfn a() {}"),
        "#[cfg(test)]\nmod tests;\nfn a() {}"
    );
    assert!(!ships("crates/plugins/tests/host.rs") && !ships("crates/testkit/src/voice.rs"));
}

fn sealed(file: &syn::File) -> Vec<&'static str> {
    let private = |visibility: &syn::Visibility| matches!(visibility, syn::Visibility::Inherited);
    let inside = |visibility: &syn::Visibility| {
        private(visibility) || matches!(visibility, syn::Visibility::Restricted(to) if to.path.is_ident("super"))
    };
    let mut wrong = vec![
        "Package has a component",
        "read makes a Package",
        "Approved holds a Package",
    ];
    for item in &file.items {
        if let syn::Item::Struct(it) = item {
            let closed = |field: &syn::Field| private(&field.vis);
            let held = |field: &&syn::Field| field.ident.as_ref().is_some_and(|name| name == "component");
            if it.ident == "Package" && it.fields.iter().find(held).is_some_and(closed) {
                wrong.retain(|rule| *rule != "Package has a component");
            }
            if it.ident == "Approved" && inside(&it.vis) && it.fields.iter().all(closed) {
                wrong.retain(|rule| *rule != "Approved holds a Package");
            }
        }
        if let syn::Item::Fn(it) = item
            && it.sig.ident == "read"
            && inside(&it.vis)
        {
            wrong.retain(|rule| *rule != "read makes a Package");
        }
    }
    wrong
}

#[test]
fn only_the_host_can_make_or_run_a_package() {
    let root = Workspace::load().expect("cargo metadata").root;
    let source = std::fs::read_to_string(root.join(RUNS_PACKAGES)).expect("the package file");
    let broken = |source: &str| sealed(&syn::parse_file(source).expect("Rust"));
    assert_eq!(broken(&source), Vec::<&str>::new(), "{RULE}");
    for (kept, opened) in [
        ("    component: Component,", "    pub component: Component,"),
        ("pub(super) fn read(", "pub fn read("),
        ("pub(super) struct Approved", "pub struct Approved"),
    ] {
        assert!(source.contains(kept), "{kept}");
        assert_eq!(broken(&source.replacen(kept, opened, 1)).len(), 1, "{opened}");
    }
}

fn manifests(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() && !path.ends_with("target") {
            found.extend(manifests(&path));
        } else if path.ends_with("plugin.json") {
            found.push(path);
        }
    }
    found
}

fn holds_a_file(folder: &Path) -> bool {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.path())
        .any(|path| !path.is_dir() || holds_a_file(&path))
}

fn read(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn shelved(plugins: &Path) -> BTreeMap<String, PathBuf> {
    let catalog = read(&plugins.join("shelf/shelf.json")).unwrap_or_default();
    let items = catalog.get("items").and_then(Value::as_array).cloned();
    let package = |item: Value| {
        let file = plugins.join("shelf").join(item.get("file")?.as_str()?);
        let folder = file.canonicalize().ok()?.parent()?.to_owned();
        Some((item.get("id")?.as_str()?.to_owned(), folder))
    };
    items.unwrap_or_default().into_iter().filter_map(package).collect()
}

fn on_the_shelf(manifest: &Path, shelf: &BTreeMap<String, PathBuf>) -> bool {
    let id = read(manifest).and_then(|manifest| manifest.get("id")?.as_str().map(str::to_owned));
    let folder = manifest.canonicalize().ok();
    let (Some(id), Some(folder)) = (id, folder.as_deref().and_then(Path::parent)) else {
        return false;
    };
    shelf.get(&id).is_some_and(|package| package == folder)
}

fn off_the_shelf(plugins: &Path) -> Vec<String> {
    let shelf = shelved(plugins);
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(plugins).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let tooling = name == "target" || NOT_PLUGINS.contains(&name.as_str());
        if tooling || !entry.path().is_dir() || !holds_a_file(&entry.path()) {
            continue;
        }
        let made = manifests(&entry.path());
        if made.is_empty() {
            wrong.push(format!("plugins/{name} holds no plugin"));
        }
        for manifest in made.iter().filter(|manifest| !on_the_shelf(manifest, &shelf)) {
            let file = manifest.strip_prefix(plugins).unwrap_or(manifest).display();
            wrong.push(format!("plugins/{file} isn't on the shelf"));
        }
    }
    wrong
}

#[test]
fn every_plugin_in_the_repository_is_on_the_shelf() {
    let root = Workspace::load().expect("cargo metadata").root;
    assert!(shelved(&root.join("plugins")).len() > 5, "the shelf can't be read");
    let found = off_the_shelf(&root.join("plugins"));
    assert!(found.is_empty(), "{RULE}\n{found:#?}");
}

#[test]
fn the_draft_folder_holds_interfaces_and_digests_only() {
    let root = Workspace::load().expect("cargo metadata").root;
    let mut held: Vec<String> = std::fs::read_dir(root.join("plugins/draft"))
        .expect("the drafts")
        .map(|entry| entry.expect("a file").file_name().to_string_lossy().into_owned())
        .collect();
    held.sort();
    assert_eq!(held, ["allowed.sha256", "video.wit"], "{RULE}");
}

#[test]
fn a_plugin_left_off_the_shelf_is_found() {
    let folder = std::env::temp_dir().join(format!("wordperch-off-the-shelf-{}", std::process::id()));
    let write = |path: &str, text: &str| {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        std::fs::write(path, text).expect("written");
    };
    write(
        "shelf/shelf.json",
        r#"{"items": [{"id": "kept", "file": "../kept/kept.wasm"}, {"id": "gone", "file": "gone.wasm"}]}"#,
    );
    write("kept/plugin.json", r#"{"id": "kept"}"#);
    write("kept/kept.wasm", "");
    write("samples/hello/plugin.json", r#"{"id": "hello"}"#);
    std::fs::create_dir_all(folder.join("testing/src")).expect("an empty leftover");
    assert_eq!(off_the_shelf(&folder), Vec::<String>::new());
    write("hidden/deep/plugin.json", r#"{"id": "hidden"}"#);
    write("gone/plugin.json", r#"{"id": "gone"}"#);
    write("notes/readme.txt", "");
    write("tests/deep/readme.txt", "");
    let found: BTreeSet<String> = off_the_shelf(&folder).into_iter().collect();
    std::fs::remove_dir_all(&folder).expect("removed");
    let expected = [
        "plugins/gone/plugin.json isn't on the shelf",
        "plugins/hidden/deep/plugin.json isn't on the shelf",
        "plugins/notes holds no plugin",
        "plugins/tests holds no plugin",
    ];
    assert_eq!(found, expected.map(str::to_owned).into());
}
