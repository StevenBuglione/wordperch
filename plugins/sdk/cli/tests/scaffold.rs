#![expect(clippy::expect_used, reason = "a helper that can't set up fails its test")]

use std::path::{Path, PathBuf};
use std::{env, fs, process};

use wordperch_plugin::manifest;
use wordperch_plugin_cli::scaffold::{Order, Place, kinds, make};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("wordperch-{name}-{}", process::id()));
        drop(fs::remove_dir_all(&path));
        fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }

    fn workspace(name: &str) -> Self {
        let folder = Self::new(name);
        fs::create_dir_all(folder.0.join("plugins")).expect("a folder");
        let members = "[workspace]\nmembers = [\"kavita\", \"samples/*\"]\n";
        fs::write(folder.0.join("plugins/Cargo.toml"), members).expect("a manifest");
        folder
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).expect(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn order(kind: &str, name: &str, place: Place) -> Order {
    Order {
        kind: kind.into(),
        name: name.into(),
        label: None,
        place,
    }
}

fn alone(folder: &Folder, sdk: Option<&str>) -> Place {
    Place::Alone {
        into: folder.0.clone(),
        sdk: sdk.map(str::to_owned),
    }
}

fn member(folder: &Folder, into: &str, register: bool) -> Place {
    Place::Workspace {
        root: folder.0.clone(),
        into: into.into(),
        register,
    }
}

#[test]
fn a_plugin_made_alone_brings_everything_it_needs() {
    let folder = Folder::new("alone");
    let names: Vec<_> = kinds().expect("kinds").into_iter().map(|kind| kind.name).collect();
    assert_eq!(
        names,
        [
            "agent-harness",
            "assistant",
            "background-music",
            "backup-storage",
            "library",
            "provider",
            "reading-aloud"
        ]
    );
    for kind in &names {
        let made = make(&order(kind, &format!("my-{kind}"), alone(&folder, None))).expect("made");
        let cargo = folder.read(&format!("my-{kind}/Cargo.toml"));
        for wanted in [
            "\n[workspace]\n",
            "\n[lints.rust]\n",
            "\n[lints.clippy]\npedantic = ",
            "\n[profile.release]\nopt-level = \"s\"\n",
        ] {
            assert!(cargo.contains(wanted), "{kind}: {wanted}\n{cargo}");
        }
        assert!(
            !cargo.contains("workspace = true") && !cargo.contains("path = "),
            "{cargo}"
        );
        let sdk = match kind.as_str() {
            "agent-harness" => "wordperch-harness",
            "library" => "wordperch-plugin-library",
            _ => "wordperch-plugin",
        };
        assert!(cargo.contains(&format!("\n{sdk} = \"{}\"\n", env!("CARGO_PKG_VERSION"))));
        for file in [
            ".gitignore",
            "clippy.toml",
            "rustfmt.toml",
            "rust-toolchain.toml",
            "src/lib.rs",
        ] {
            assert!(made.folder.join(file).is_file(), "{kind}: {file}");
        }
        let guide = folder.read(&format!("my-{kind}/AGENTS.md"));
        assert!(
            guide.contains("wordperch-plugin test") && !guide.contains("tools/dev"),
            "{guide}"
        );
        let (_, report) = manifest::check(&folder.read(&format!("my-{kind}/plugin.json")));
        assert!(report.ok(), "{kind}: {report:?}");
    }
}

#[test]
fn the_sdk_can_come_from_a_folder_or_a_git_address() {
    let folder = Folder::new("sdk");
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let from = sdk.display().to_string();
    make(&order("library", "by-path", alone(&folder, Some(&from)))).expect("made");
    let cargo = folder.read("by-path/Cargo.toml");
    let real = sdk.canonicalize().expect("the SDK").display().to_string();
    assert!(
        cargo.contains(&format!("\nwordperch-plugin = {{ path = \"{real}/rust\" }}\n")),
        "{cargo}"
    );
    assert!(cargo.contains(&format!(
        "\nwordperch-plugin-library = {{ path = \"{real}/library\" }}\n"
    )));

    let git = "https://git.example/wordperch";
    make(&order("assistant", "by-git", alone(&folder, Some(git)))).expect("made");
    let cargo = folder.read("by-git/Cargo.toml");
    assert!(
        cargo.ends_with(&format!(
            "[patch.crates-io]\nwordperch-plugin = {{ git = \"{git}\" }}\n"
        )),
        "{cargo}"
    );

    let empty = folder.0.display().to_string();
    let refused = make(&order("assistant", "by-mistake", alone(&folder, Some(&empty)))).expect_err("no SDK there");
    assert!(refused.contains("the wordperch-plugin crate isn't there"), "{refused}");
    assert!(!folder.0.join("by-mistake").exists());
}

#[test]
fn a_plugin_made_in_a_checkout_joins_its_workspace() {
    let folder = Folder::workspace("member");
    make(&order("reading-aloud", "my-voice", member(&folder, "plugins", true))).expect("made");
    let cargo = folder.read("plugins/my-voice/Cargo.toml");
    assert!(cargo.contains("[lints]\nworkspace = true\n") && cargo.contains("wordperch-plugin.workspace = true"));
    assert!(!folder.0.join("plugins/my-voice/clippy.toml").exists());
    let guide = folder.read("plugins/my-voice/AGENTS.md");
    assert!(guide.contains("plugins/my-voice/my-voice.wasm"), "{guide}");
    let listed = "members = [\"kavita\", \"samples/*\", \"my-voice\"]";
    assert!(folder.read("plugins/Cargo.toml").contains(listed));

    make(&order("library", "covered", member(&folder, "plugins/samples", true))).expect("made");
    make(&order("library", "scratch", member(&folder, "plugins", false))).expect("made");
    assert!(folder.read("plugins/Cargo.toml").contains(listed));
    make(&order(
        "library",
        "nested",
        member(&folder, "plugins/mine/samples", true),
    ))
    .expect("made");
    assert!(
        folder
            .read("plugins/Cargo.toml")
            .contains("\"my-voice\", \"mine/samples/nested\"]")
    );
}

#[test]
fn what_would_break_the_build_is_refused_with_a_reason() {
    let folder = Folder::workspace("refused");
    make(&order("library", "my-library", member(&folder, "plugins", true))).expect("made");
    let before = folder.read("plugins/Cargo.toml");
    let long = "a".repeat(41);
    for (kind, name, into, reason) in [
        ("library", "my-library", "plugins", "already exists"),
        ("library", "My_Library", "plugins", "not a plugin id"),
        ("library", "a", "plugins", "not a plugin id"),
        ("library", "trailing-", "plugins", "not a plugin id"),
        ("library", "two--dashes", "plugins", "not a plugin id"),
        ("library", &long, "plugins", "not a plugin id"),
        ("library", "std", "plugins", "a name Cargo or WordPerch"),
        ("library", "wordperch-plugin", "plugins", "a name Cargo or WordPerch"),
        (
            "widget",
            "ok-name",
            "plugins",
            "the kinds are agent-harness, assistant, background-music, backup-storage, library",
        ),
        ("library", "ok-name", "../elsewhere", "inside the repository"),
        ("library", "ok-name", "plugins/../..", "inside the repository"),
        ("library", "ok-name", "/tmp", "inside the repository"),
        ("library", "ok-name", "apps", "live under plugins/"),
    ] {
        let refused = make(&order(kind, name, member(&folder, into, true))).expect_err(name);
        assert!(refused.contains(reason), "{name}: {refused}");
    }
    for label in ["Say \"hi\"", "{braces}", "", &long] {
        let labelled = Order {
            label: Some(label.into()),
            ..order("library", "ok-name", alone(&folder, None))
        };
        assert!(make(&labelled).expect_err(label).contains("the label must be"));
    }
    assert!(!folder.0.join("ok-name").exists() && !folder.0.join("plugins/ok-name").exists());
    assert_eq!(folder.read("plugins/Cargo.toml"), before);
}
