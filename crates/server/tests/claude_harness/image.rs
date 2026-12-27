use crate::*;

pub(super) fn file(dir: &std::path::Path, name: &str, bytes: &[u8], mode: u32) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

pub(super) fn elf(loader: &str) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x100];
    let mut put = |at: usize, value: &[u8]| {
        bytes.get_mut(at..at + value.len()).unwrap().copy_from_slice(value);
    };
    put(0, &[0x7f, b'E', b'L', b'F', 2, 1]);
    put(0x20, &0x40u64.to_le_bytes());
    put(0x36, &0x38u16.to_le_bytes());
    put(0x38, &1u16.to_le_bytes());
    put(0x40, &3u32.to_le_bytes());
    put(0x48, &0x80u64.to_le_bytes());
    put(0x60, &(u64::try_from(loader.len()).unwrap() + 1).to_le_bytes());
    put(0x80, loader.as_bytes());
    bytes
}

#[test]
fn only_anthropics_unmodified_program_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let program = elf("/lib64/ld-linux-x86-64.so.2");
    let path = file(dir.path(), "claude", &program, 0o755);
    let published = BTreeMap::from([(VERSION.to_owned(), hex(&sha2::Sha256::digest(&program)))]);
    let install = claude::verify(&path, &published).unwrap();
    assert_eq!(install.version, VERSION);
    assert_eq!(format!("{install:?}"), "ClaudeInstall(2.1.337)");
    let refusal = |name: &str, bytes: &[u8], mode: u32| {
        claude::verify(&file(dir.path(), name, bytes, mode), &published).unwrap_err()
    };
    assert_eq!(refusal("wrapper", b"#!/bin/sh\nexec claude", 0o755), Wrapper);
    assert_eq!(
        refusal("patched", &elf("/nix/store/x-glibc/lib/ld-linux-x86-64.so.2"), 0o755),
        Patched
    );
    assert_eq!(
        refusal("other", &elf("/lib64/ld-linux-x86-64.so.2")[..0xff], 0o755),
        Unknown
    );
    assert_eq!(refusal("shared", &program, 0o777), SharedWrite);
    assert_eq!(refusal("plain", &program, 0o644), NotAFile);
    assert_eq!(
        claude::verify(&dir.path().join("none"), &published).unwrap_err(),
        Missing
    );
    assert_eq!(
        claude::interpreter(&path).as_deref(),
        Some("/lib64/ld-linux-x86-64.so.2")
    );
}

fn assert_launchable(created: &[Value]) {
    let version = created.iter().find(|run| run["Cmd"] == json!(["--version"])).unwrap();
    let marker = format!("{}=", claude::NONCE);
    let set = version["Env"].as_array().unwrap();
    let nonce = set.iter().find_map(|set| set.as_str()?.strip_prefix(&marker)).unwrap();
    assert!((32..=64).contains(&nonce.len()) && nonce.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[tokio::test]
async fn the_image_plan_waits_refuses_and_qualifies() {
    let world = world().await;
    let dir = tempfile::tempdir().unwrap();
    let program = elf("/lib64/ld-linux-x86-64.so.2");
    let path = file(dir.path(), "claude", &program, 0o755);
    let sha = hex(&sha2::Sha256::digest(&program));
    let published = BTreeMap::from([(VERSION.to_owned(), sha.clone())]);
    let glibc = dir.path().join("glibc");
    std::fs::create_dir(&glibc).unwrap();
    for name in ["ld-linux-x86-64.so.2"]
        .iter()
        .chain(wordperch_agents::libraries::LIBRARIES.iter())
    {
        file(&glibc, name, b"synthetic library", 0o755);
    }
    let trust = file(dir.path(), "ca.pem", b"synthetic trust store", 0o644);
    let hosting = wordperch_agents::host::Hosting {
        prepare: Arc::clone(&world.hosting.prepare),
        proxy: Arc::clone(&world.hosting.proxy),
        recipes: Arc::new(wordperch_agents::recipes::book::Recipes::only_bundled()),
    };
    let launcher: claude::LauncherFn = Arc::new(|| Ok(b"synthetic launcher".to_vec()));
    let env = |pairs: Vec<(&'static str, String)>| -> wordperch_agents::host::Env {
        Arc::new(move |name| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone()))
    };
    let plan = |e: &wordperch_agents::host::Env| {
        claude::plan_with(
            &world.runtime,
            e,
            &hosting,
            &published,
            Arc::clone(&launcher),
            Arc::clone(&world.hosting.harnesses),
        )
        .unwrap()
    };
    let waits = |p: &wordperch_agents::updates::HarnessPlan| match &p.source {
        ProgramSource::Refused(reason) => reason.clone(),
        other @ (ProgramSource::Local(_) | ProgramSource::Bytes(_) | ProgramSource::Supplied(_)) => panic!("{other:?}"),
    };
    assert_eq!(waits(&plan(&env(vec![]))), wordperch_agents::host::VENDOR_WAITING);
    let chosen = path.display().to_string();
    assert_eq!(
        waits(&plan(&env(vec![("WORDPERCH_CLAUDE_PROGRAM", chosen.clone())]))),
        "Set WORDPERCH_CLAUDE_GLIBC to the folder holding the C library Claude needs"
    );
    let wrapper = file(dir.path(), "wrapper", b"#!/bin/sh\n", 0o755).display().to_string();
    let glibc_set = ("WORDPERCH_CLAUDE_GLIBC", glibc.display().to_string());
    let refused = plan(&env(vec![("WORDPERCH_CLAUDE_PROGRAM", wrapper), glibc_set.clone()]));
    assert!(waits(&refused).starts_with("The chosen Claude program is refused: That is a launcher script"));
    let trust_set = ("WORDPERCH_CLAUDE_TRUST_STORE", trust.display().to_string());
    let ready = plan(&env(vec![("WORDPERCH_CLAUDE_PROGRAM", chosen), glibc_set, trust_set]));
    assert!(ready.unmanaged);
    assert_eq!(ready.recipe.version, VERSION);
    let layout = (ready.layout)(&program).unwrap();
    assert_eq!(layout.labels[claude::LABEL], sha);
    assert_eq!(
        layout.labels[claude::LAUNCH_LABEL],
        hex(&sha2::Sha256::digest(b"synthetic launcher"))
    );
    assert_eq!(layout.entrypoint, [claude::BINARY]);
    assert!(layout.files.iter().any(|f| f.path == "opt/claude/launch"));
    qualifies(&world, &sha, &ready).await;
}

async fn qualifies(world: &World, sha: &str, ready: &wordperch_agents::updates::HarnessPlan) {
    world.engine.image(
        "wp/claude:candidate",
        json!({claude::LABEL: sha, claude::LAUNCH_LABEL: "1a".repeat(32)}),
    );
    let candidate = id("wp/claude:candidate");
    let signed_out = json!({"loggedIn": false}).to_string();
    world
        .engine
        .queue(&candidate, Transcript::new(0).stdout("2.1.337 (Claude Code)\n"));
    world.engine.queue(&candidate, Transcript::new(0).stdout(&signed_out));
    assert_eq!((ready.smoke)(candidate.clone()).await, Vec::<String>::new());
    assert_launchable(&world.engine.created());
    let signed_in = json!({"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty"}).to_string();
    world
        .engine
        .queue(&candidate, Transcript::new(0).stdout("2.0.1 (Claude Code)\n"));
    world.engine.queue(&candidate, Transcript::new(0).stdout(&signed_in));
    assert_eq!(
        (ready.smoke)(candidate).await,
        [
            "Claude reported another version",
            "Claude did not report signed out in an empty volume"
        ]
    );
    assert!(world.engine.volumes().is_empty(), "the scratch volumes are removed");
}

fn approved(program: &str, state: &std::path::Path) -> wordperch_agents::recipes::book::Recipes {
    use wordperch_agents::recipes::{book, programs};
    let recipes = book::Recipes::open(state, book::Trust::default());
    let terms = &programs::program(program).unwrap().terms;
    recipes.approve(program, terms, std::time::SystemTime::now()).unwrap();
    recipes
}

#[tokio::test]
async fn an_approved_claude_is_downloaded_with_its_libraries_when_no_file_is_set() {
    let world = world().await;
    let state = tempfile::tempdir().unwrap();
    let hosting = wordperch_agents::host::Hosting {
        prepare: Arc::clone(&world.hosting.prepare),
        proxy: Arc::clone(&world.hosting.proxy),
        recipes: Arc::new(approved("claude", state.path())),
    };
    let none: wordperch_agents::host::Env = Arc::new(|_| None);
    let launcher: claude::LauncherFn = Arc::new(|| Ok(b"synthetic launcher".to_vec()));
    let plan = claude::plan_with(
        &world.runtime,
        &none,
        &hosting,
        &BTreeMap::new(),
        launcher,
        Arc::clone(&world.hosting.harnesses),
    )
    .unwrap();
    let ProgramSource::Supplied(supply) = &plan.source else {
        panic!("{:?}", plan.source);
    };
    let bundled = wordperch_agents::recipes::bundled("claude").unwrap();
    let download = &bundled.downloads["linux/amd64"];
    let wordperch_agents::cache::Placed::Download(program) = &supply.program else {
        panic!("{:?}", supply.program);
    };
    assert_eq!((&program.source, &program.sha256), (&download.source, &download.sha256));
    assert_eq!(supply.extras.len(), download.libraries.len());
    assert_eq!(plan.recipe.version, bundled.version);
    assert!(!plan.unmanaged);
}
