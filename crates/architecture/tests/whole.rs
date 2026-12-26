#![expect(clippy::expect_used, reason = "tests and their helpers fail by panicking")]

use std::fs;
use std::path::{Path, PathBuf};

use wordperch_architecture::modules::outside_every_crate;
use wordperch_architecture::{Workspace, tracked_rust_files};

const CRATES: [&str; 4] = ["crates", "plugins", "programs", "xtask"];
const TEMPLATES: &str = "plugins/sdk/cli/templates";

fn targets(workspace: &Workspace) -> Vec<PathBuf> {
    workspace
        .members()
        .flat_map(|package| &package.targets)
        .map(|target| target.src_path.clone().into_std_path_buf())
        .collect()
}

fn crates_new_makes(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(root.join(TEMPLATES))
        .expect("the plugin templates")
        .map(|kind| kind.expect("a template").path())
        .filter(|kind| kind.join("kind.json").is_file())
        .map(|kind| kind.join("src/lib.rs"))
        .collect()
}

#[test]
fn every_source_file_is_part_of_a_crate() {
    let server = Workspace::load().expect("cargo metadata");
    let plugins = Workspace::load_plugins().expect("cargo metadata");
    let mut roots = targets(&server);
    roots.extend(targets(&plugins));
    roots.extend(crates_new_makes(&server.root));
    let files = tracked_rust_files(&server.root);
    let files = files
        .into_iter()
        .filter(|file| CRATES.iter().any(|folder| file.starts_with(folder)));
    let lost = outside_every_crate(&server.root, files, roots).expect("Rust sources");
    assert!(
        lost.is_empty(),
        "no crate has these files, so nothing in them is compiled or tested. A merge may have dropped their `mod` line: \
         {lost:#?}"
    );
}

const SOURCES: [(&str, &str); 14] = [
    (
        "src/lib.rs",
        "mod plain;\nmod folder;\nmod inline {\n    mod inner;\n    #[path = \"moved.rs\"]\n    mod named;\n}\n\
         #[path = \"shared/other.rs\"]\nmod renamed;\n#[path = \"placed\"]\nmod held {\n    mod kept;\n}\n\
         include!(\"pasted.rs\");\nmod r#type;\n#[cfg(test)]\nmod tests;\n",
    ),
    ("src/plain.rs", "mod deep;\nmod within {\n    mod deeper;\n}\n"),
    ("src/plain/deep.rs", ""),
    ("src/plain/within/deeper.rs", ""),
    ("src/folder/mod.rs", "mod next;\n"),
    ("src/folder/next.rs", ""),
    ("src/inline/inner.rs", ""),
    ("src/inline/moved.rs", ""),
    ("src/shared/other.rs", "mod sibling;\n"),
    ("src/shared/sibling.rs", ""),
    ("src/placed/kept.rs", ""),
    ("src/pasted.rs", "const PASTED: u8 = 1;\n"),
    ("src/type.rs", ""),
    ("src/tests.rs", "#[test]\nfn a_test() {}\n"),
];

fn lost_without(line: Option<(&str, &str)>) -> Vec<String> {
    let folder = tempfile::tempdir().expect("a folder");
    for (file, code) in SOURCES {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        let code = match line {
            Some((from, line)) if from == file => {
                assert_eq!(code.matches(line).count(), 1, "{line}");
                code.replace(line, "")
            }
            _ => code.to_owned(),
        };
        fs::write(path, code).expect("a source file");
    }
    let files = SOURCES.map(|(file, _)| PathBuf::from(file));
    let roots = [folder.path().join("src/lib.rs")];
    let lost = outside_every_crate(folder.path(), files, roots).expect("Rust sources");
    lost.iter().map(|file| file.display().to_string()).collect()
}

#[test]
fn a_dropped_line_names_the_files_it_loses() {
    assert_eq!(lost_without(None), Vec::<String>::new());
    let lib = "src/lib.rs";
    for (file, line, lost) in [
        (lib, "#[cfg(test)]\nmod tests;\n", &["src/tests.rs"][..]),
        (
            lib,
            "mod plain;\n",
            &["src/plain.rs", "src/plain/deep.rs", "src/plain/within/deeper.rs"],
        ),
        (lib, "mod folder;\n", &["src/folder/mod.rs", "src/folder/next.rs"]),
        (lib, "mod inner;\n", &["src/inline/inner.rs"]),
        (
            lib,
            "#[path = \"moved.rs\"]\n    mod named;\n",
            &["src/inline/moved.rs"],
        ),
        (
            lib,
            "#[path = \"shared/other.rs\"]\nmod renamed;\n",
            &["src/shared/other.rs", "src/shared/sibling.rs"],
        ),
        (lib, "mod kept;\n", &["src/placed/kept.rs"]),
        (lib, "include!(\"pasted.rs\");\n", &["src/pasted.rs"]),
        (lib, "mod r#type;\n", &["src/type.rs"]),
        ("src/plain.rs", "mod deep;\n", &["src/plain/deep.rs"]),
        ("src/plain.rs", "mod deeper;\n", &["src/plain/within/deeper.rs"]),
        ("src/folder/mod.rs", "mod next;\n", &["src/folder/next.rs"]),
        ("src/shared/other.rs", "mod sibling;\n", &["src/shared/sibling.rs"]),
    ] {
        assert_eq!(lost_without(Some((file, line))), lost, "{file} without {line}");
    }
}
