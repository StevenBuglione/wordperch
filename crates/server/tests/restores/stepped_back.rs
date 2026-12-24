use wordperch_plugins::package;

use super::upgraded::Lived;
use super::*;

const AI: [&str; 4] = [
    "wordperch-antigravity",
    "wordperch-claude",
    "wordperch-codex",
    "wordperch-opencode",
];
const ADDED: [&str; 2] = ["openlibrary", "wordperch-music-files"];
const MOVED: [&str; 2] = ["s3-storage", "wordperch-kavita"];
const GUARD: &str = "import pathlib, runpy, sys
household = runpy.run_path(sys.argv[1])
household['inspect'](pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3]), rehearsal=True)";

fn copy(from: &Path, to: &Path) {
    let copied = Command::new("cp").arg("-a").args([from, to]).status().unwrap();
    assert!(copied.success());
}

impl Server {
    fn has_todays_ai(&self) {
        let placed = self.state().join("plugins");
        fs::create_dir_all(&placed).unwrap();
        for id in AI {
            let file = format!("{id}.wasm");
            let bytes = fs::read(plugin::shelf_of(&self.program).join(&file)).unwrap();
            fs::write(placed.join(&file), &bytes).unwrap();
            let settled = fs::File::options().write(true).open(placed.join(file)).unwrap();
            settled.set_modified(std::time::UNIX_EPOCH).unwrap();
            let granted = json!(package::manifest(&bytes).unwrap().permissions);
            let digest = package::sha256(&bytes);
            self.sql(&format!(
                "INSERT INTO plugin_installation(id,enabled,granted_json,settings_json,updated_at,reviewed_sha256)
                 VALUES('{id}',1,'{granted}','{{\"providerDigest\":\"{digest}\"}}',1,'{digest}')"
            ));
        }
    }

    fn plugins(&self) -> Vec<String> {
        let list = self.as_owner("GET", "admin/plugins").body;
        let mut plugins: Vec<String> = list["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .map(|plugin| format!("{} {} {}", plugin["id"], plugin["version"], plugin["status"]).replace('"', ""))
            .collect();
        plugins.sort();
        plugins
    }

    fn set_aside(&self, name: &str) -> PathBuf {
        let data = self.root.join(name);
        fs::create_dir(&data).unwrap();
        copy(&self.state(), &data.join("state"));
        copy(&self.root.join("assets"), &data.join("assets"));
        fs::copy(self.root.join("key"), data.join("key.tink")).unwrap();
        data
    }

    fn put_back(&self, data: &Path) {
        for folder in ["state", "assets"] {
            fs::rename(self.root.join(folder), self.root.join(format!("newer-{folder}"))).unwrap();
            copy(&data.join(folder), &self.root.join(folder));
        }
    }

    fn told_why_it_will_not_start(&self) -> Option<String> {
        let mut process = self.command(&[]).stderr(Stdio::piped()).spawn().unwrap();
        let begun = Instant::now();
        loop {
            if let Some(status) = process.try_wait().unwrap() {
                assert!(!status.success());
                let mut said = String::new();
                process.stderr.take().unwrap().read_to_string(&mut said).unwrap();
                return Some(said);
            }
            let answered = self.try_ask("GET", "setup/status", None, None);
            if answered.is_some_and(|reply| reply.status == 200) {
                process.kill().unwrap();
                process.wait().unwrap();
                return None;
            }
            assert!(begun.elapsed() < PATIENCE);
            pause();
        }
    }
}

impl Lived {
    fn still_works(&self, book: &str) {
        let opened = self.opens(book);
        assert_eq!(opened.status, 200, "the library answers: {}", opened.body);
        self.server.copies_one_more();
    }
}

#[test]
#[ignore = "WORDPERCH_OLDER_SERVER names a server from before #349, and the content helper is beside both"]
fn the_owners_server_upgrades_and_steps_back() {
    let older = PathBuf::from(std::env::var("WORDPERCH_OLDER_SERVER").unwrap());
    let mut lived = Lived::on(older.to_str().unwrap());
    lived.server.until("the books are listed", || lived.books().len() > 2);
    for id in ADDED {
        lived.server.adds(id);
    }
    lived.server.stop();
    lived.server.has_todays_ai();
    lived.server.start();
    let (books, kept, used) = (lived.books(), lived.kept(), lived.server.plugins());
    println!("before: {used:?}");
    assert!(
        used.len() == AI.len() + ADDED.len() && used.iter().all(|plugin| plugin.ends_with("ACTIVE")),
        "{used:?}"
    );
    lived.still_works(&books[0]);
    lived.server.stop();
    let before = lived.server.set_aside("before");

    lived.server.program = plugin::BUILT.into();
    lived.server.start();
    let after = lived.server.plugins();
    println!("after: {after:?}");
    assert!(used.iter().all(|plugin| after.contains(plugin)), "{after:?}");
    assert_eq!(after.len(), used.len() + MOVED.len());
    assert_eq!(
        MOVED.map(|id| lived.server.plugin(id)["state"].clone()),
        ["INSTALLED"; 2]
    );
    assert_eq!((lived.books(), lived.kept()), (books.clone(), kept.clone()));
    lived.still_works(&books[1]);
    lived.server.stop();
    let upgraded = lived.server.set_aside("after");
    let household = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/household");
    let guarded = Command::new("python3")
        .args(["-I", "-c", GUARD])
        .args([&household, &upgraded, &before])
        .env("WORDPERCH_HOME", &lived.server.root)
        .status()
        .unwrap();
    assert!(guarded.success(), "the household update would accept this upgrade");

    lived.server.program.clone_from(&older);
    let refused = lived.server.told_why_it_will_not_start();
    println!("the earlier build on the upgraded data: {refused:?}");
    if refused.is_some() {
        assert_eq!(lived.kept(), kept, "refusing changes nothing");
        lived.server.program = plugin::BUILT.into();
        lived.server.start();
        assert_eq!((lived.server.plugins(), lived.kept()), (after, kept.clone()));
        lived.server.stop();
        lived.server.program = older;
        lived.server.put_back(&before);
    }
    lived.server.start();
    println!("the earlier build: {:?}", lived.server.plugins());
    assert_eq!((lived.books(), lived.kept()), (books.clone(), kept));
    let running = lived.server.plugins();
    assert!(used.iter().all(|plugin| running.contains(plugin)), "{running:?}");
    lived.still_works(&books[2]);
}
