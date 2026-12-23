use crate::*;

fn archive(entries: &[TarEntry]) -> Vec<u8> {
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gzip.write_all(&tar::write(entries)).unwrap();
    gzip.finish().unwrap()
}

#[tokio::test]
async fn the_plan_waits_for_the_owners_archive_and_builds_the_image_from_it() {
    let world = world().await;
    let runtime = world.hosting.runtime.clone().unwrap();
    let recipes = wordperch_agents::recipes::book::Recipes::only_bundled();
    let folder = world.dir.path();
    let settings = |pairs: Vec<(&'static str, String)>| -> Env {
        Arc::new(move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone()))
    };
    let unplaced = opencode::plan(&runtime, &settings(vec![]), &recipes).unwrap();
    assert!(
        matches!(unplaced.source, ProgramSource::Refused(ref why) if *why == waiting("opencode", &wordperch_agents::recipes::bundled("opencode").unwrap().version))
    );
    let archive_path = folder.join("opencode.tar.gz");
    let no_glibc = opencode::plan(
        &runtime,
        &settings(vec![("WORDPERCH_OPENCODE_ARCHIVE", archive_path.display().to_string())]),
        &recipes,
    )
    .unwrap();
    assert!(matches!(no_glibc.source, ProgramSource::Refused(ref why) if why.contains("WORDPERCH_OPENCODE_GLIBC")));

    let glibc = folder.join("glibc");
    std::fs::create_dir_all(&glibc).unwrap();
    for library in [
        "ld-linux-x86-64.so.2",
        "libc.so.6",
        "libm.so.6",
        "libpthread.so.0",
        "libdl.so.2",
        "librt.so.1",
    ] {
        std::fs::write(glibc.join(library), b"synthetic library").unwrap();
    }
    let trust = folder.join("trust.crt");
    std::fs::write(&trust, b"synthetic trust store").unwrap();
    let plan = opencode::plan(
        &runtime,
        &settings(vec![
            ("WORDPERCH_OPENCODE_ARCHIVE", archive_path.display().to_string()),
            ("WORDPERCH_CLAUDE_GLIBC", glibc.display().to_string()),
            ("WORDPERCH_OPENCODE_TRUST_STORE", trust.display().to_string()),
        ]),
        &recipes,
    )
    .unwrap();
    assert!(matches!(plan.source, ProgramSource::Local(ref path) if *path == archive_path));
    assert_eq!(plan.recipe.program, "opencode");

    let program = b"synthetic opencode".to_vec();
    let layout = (plan.layout)(&archive(&[
        TarEntry::new("opencode", Some(program.clone()), 0x1ed).unwrap()
    ]))
    .unwrap();
    assert_eq!(layout.entrypoint, [opencode::BINARY]);
    assert_eq!(layout.labels[opencode::LABEL], wordperch_agents::sha256(&program));
    let paths: Vec<&str> = layout.files.iter().map(|f| f.path.as_str()).collect();
    for path in [
        "opt/opencode/opencode",
        "lib64/ld-linux-x86-64.so.2",
        "lib/libc.so.6",
        "etc/ssl/certs/ca-certificates.crt",
        "etc/passwd",
        "tmp",
    ] {
        assert!(paths.contains(&path), "{path}");
    }
    let two = archive(&[
        TarEntry::new("opencode", Some(program.clone()), 0x1ed).unwrap(),
        TarEntry::new("extra", Some(program), 0x1ed).unwrap(),
    ]);
    assert!((plan.layout)(&two).is_err());

    world.engine.script(&id(OPENCODE), Transcript::new(0).stdout("2.5.1\n"));
    assert_eq!((plan.smoke)(id(OPENCODE)).await, Vec::<String>::new());
    let version = world.engine.created().pop().unwrap();
    assert_eq!(version["Cmd"], json!(["--version"]));
    world.engine.script(&id(OPENCODE), Transcript::new(0).stdout("2.4.0\n"));
    assert_eq!(
        (plan.smoke)(id(OPENCODE)).await,
        ["OpenRouter's program reported another version"]
    );
}

fn approved(program: &str, state: &std::path::Path) -> wordperch_agents::recipes::book::Recipes {
    use wordperch_agents::recipes::{book, programs};
    let recipes = book::Recipes::open(state, book::Trust::default());
    let terms = &programs::program(program).unwrap().terms;
    recipes.approve(program, terms, std::time::SystemTime::now()).unwrap();
    recipes
}

#[tokio::test]
async fn an_approved_opencode_is_downloaded_with_its_libraries() {
    let world = world().await;
    let runtime = world.hosting.runtime.clone().unwrap();
    let state = tempfile::tempdir().unwrap();
    let none: Env = Arc::new(|_| None);
    let plan = opencode::plan(&runtime, &none, &approved("opencode", state.path())).unwrap();
    let ProgramSource::Supplied(supply) = &plan.source else {
        panic!("{:?}", plan.source);
    };
    assert!(matches!(&supply.program, wordperch_agents::cache::Placed::Download(_)));
    assert_ne!(supply.extras.len(), 0);
}
