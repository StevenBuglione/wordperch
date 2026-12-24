use wordperch_architecture::Workspace;

fn quoted(text: &str, quote: char) -> Vec<String> {
    text.split(quote).skip(1).step_by(2).map(str::to_owned).collect()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(start)?;
    Some(rest.split_once(end)?.0)
}

#[test]
fn the_server_knows_the_languages_the_app_is_written_in() {
    let root = Workspace::load().expect("cargo metadata").root;
    let app = std::fs::read_to_string(root.join("apps/flutter/lib/reader/i18n/language.dart")).expect("the app's list");
    let app = between(&app, "const readerLocales = [", "];").expect("the app's list moved: update this test");
    let shown: Vec<String> = app
        .lines()
        .filter(|line| !line.contains("kDebugMode"))
        .flat_map(|line| quoted(line, '\''))
        .collect();
    let server = std::fs::read_to_string(root.join("crates/sources-api/src/lib.rs")).expect("the server's list");
    let server = between(&server, "pub const LANGUAGES", ";\npub").expect("the server's list moved: update this test");
    let known = quoted(server, '"');
    assert_eq!(known, shown);
}
