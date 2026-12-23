use crate::*;

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let entries: Vec<TarEntry> = files
        .iter()
        .map(|(path, bytes)| TarEntry::new(path, Some(bytes.to_vec()), 0o755).unwrap())
        .collect();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&tar::write(&entries)).unwrap();
    gz.finish().unwrap()
}

#[test]
fn the_image_holds_the_unmodified_program() {
    let program: &[u8] = b"\x7fELF synthetic codex";
    assert_eq!(
        codex::unpack(&archive(&[("codex-x86_64-unknown-linux-musl", program)])).unwrap(),
        program
    );
    assert!(codex::unpack(&archive(&[("codex", program), ("extra", b"x")])).is_err());
    assert!(codex::unpack(&archive(&[("other", program)])).is_err());
    assert!(codex::unpack(b"not gzip").is_err());
    let dir = tempfile::tempdir().unwrap();
    let trust = dir.path().join("ca.crt");
    std::fs::write(&trust, b"synthetic roots").unwrap();
    let layout = codex::archive_layout(trust, None)(&archive(&[("codex", program)])).unwrap();
    assert_eq!(layout.entrypoint, [codex::BINARY]);
    assert_eq!(layout.labels[codex::LABEL], hex(&sha2::Sha256::digest(program)));
    let paths: Vec<&str> = layout.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"opt/codex/codex"));
    assert!(!paths.contains(&"opt/codex/codex-code-mode-host"));
    let bundled = wordperch_agents::recipes::bundled("codex").unwrap();
    let companions = &bundled.downloads[wordperch_agents::recipes::document::AMD64].companions;
    let program = companions.iter().map(|one| (one.name.clone(), b"companion".to_vec()));
    let layout = codex::layout(&dir.path().join("ca.crt"), b"codex".to_vec(), program.collect()).unwrap();
    let companion = layout.files.iter().find(|f| f.path == "opt/codex/codex-code-mode-host");
    assert_eq!(companion.unwrap().mode, 0o755);
}

#[tokio::test]
async fn the_plan_waits_for_the_archive_and_checks_the_version() {
    let world = world().await;
    let runtime = world.hosting.runtime.clone().unwrap();
    let hosting = wordperch_agents::host::Hosting {
        prepare: Arc::clone(&world.hosting.prepare),
        proxy: Arc::clone(&world.hosting.proxy),
        recipes: Arc::new(wordperch_agents::recipes::book::Recipes::only_bundled()),
    };
    let none: wordperch_agents::host::Env = Arc::new(|_| None);
    let waiting = codex::plan(&runtime, &none, &hosting).unwrap();
    assert_eq!(
        (waiting.smoke)(world.image.clone()).await,
        [wordperch_agents::host::waiting(
            "codex",
            &wordperch_agents::recipes::bundled("codex").unwrap().version
        )]
    );
    let placed: wordperch_agents::host::Env =
        Arc::new(|name| (name == "WORDPERCH_CODEX_ARCHIVE").then(|| "/srv/codex.tar.gz".to_owned()));
    let plan = codex::plan(&runtime, &placed, &hosting).unwrap();
    assert!(matches!(plan.source, wordperch_agents::images::ProgramSource::Local(_)));
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout("codex-cli 0.180.0\n"));
    assert_eq!((plan.smoke)(world.image.clone()).await.len(), 0);
    world
        .engine
        .queue(&world.image, Transcript::new(0).stdout("codex-cli 0.1.0\n"));
    assert_eq!(
        (plan.smoke)(world.image.clone()).await,
        ["ChatGPT reported another version"]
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
async fn an_approved_codex_is_downloaded_when_no_archive_is_set() {
    let world = world().await;
    let runtime = world.hosting.runtime.clone().unwrap();
    let state = tempfile::tempdir().unwrap();
    let hosting = wordperch_agents::host::Hosting {
        prepare: Arc::clone(&world.hosting.prepare),
        proxy: Arc::clone(&world.hosting.proxy),
        recipes: Arc::new(approved("codex", state.path())),
    };
    let none: wordperch_agents::host::Env = Arc::new(|_| None);
    let plan = codex::plan(&runtime, &none, &hosting).unwrap();
    let wordperch_agents::images::ProgramSource::Supplied(supply) = &plan.source else {
        panic!("{:?}", plan.source);
    };
    assert!(matches!(&supply.program, wordperch_agents::cache::Placed::Download(_)));
    let extras: Vec<&str> = supply.extras.iter().map(|pin| pin.source.as_str()).collect();
    assert_eq!(extras.len(), 1);
    assert!(extras[0].contains("/codex-code-mode-host-"));
}
