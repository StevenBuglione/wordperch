const DISCS: [&str; 4] = ["disc", "disk", "cd", "dvd"];
const PIECES: [&str; 7] = ["part", "pt", "teil", "disc", "disk", "cd", "file"];

fn after_last(text: &str, at: char) -> &str {
    text.rsplit_once(at).map_or(text, |(_, last)| last)
}

pub(super) fn suffix(path: &str) -> &str {
    after_last(path, '/').rsplit_once('.').map_or("", |(_, suffix)| suffix)
}

pub(super) fn stem(path: &str) -> &str {
    let name = after_last(path, '/');
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

fn between(c: char) -> bool {
    c.is_whitespace() || matches!(c, '-' | '–' | '—' | '_' | '.' | ',' | ':' | '#' | '(' | '[' | ')' | ']')
}

fn numbered<'a>(text: &'a str, words: &[&str]) -> Option<(&'a str, u32)> {
    let text = text.trim_end_matches(between);
    let digits = text.len() - text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (rest, number) = text.split_at_checked(text.len() - digits)?;
    let number = number.parse().ok()?;
    let rest = rest.trim_end_matches(between);
    words.iter().find_map(|word| {
        let start = rest.len().checked_sub(word.len())?;
        let (before, last) = rest.split_at_checked(start)?;
        let apart = before.is_empty() || before.ends_with(between);
        (apart && last.eq_ignore_ascii_case(word)).then(|| (before.trim_end_matches(between), number))
    })
}

fn one_of_many(text: &str) -> Option<(&str, u32)> {
    let text = text.trim_end_matches(between);
    let (rest, all) = text.rsplit_once(char::is_whitespace)?;
    let (rest, of) = rest.trim_end().rsplit_once(char::is_whitespace)?;
    if !of.eq_ignore_ascii_case("of") || all.is_empty() || !all.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rest = rest.trim_end();
    let digits = rest.len() - rest.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (name, number) = rest.split_at_checked(rest.len() - digits)?;
    let number = number.parse().ok()?;
    let name = PIECES.iter().fold(name.trim_end_matches(between), |name, word| {
        let shorter = name
            .len()
            .checked_sub(word.len())
            .and_then(|at| name.split_at_checked(at));
        match shorter {
            Some((before, last)) if last.eq_ignore_ascii_case(word) && before.ends_with(between) => {
                before.trim_end_matches(between)
            }
            Some(_) | None => name,
        }
    });
    Some((name, number))
}

pub(super) fn shelf(path: &str) -> (&str, Option<u32>) {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let start = folder.rfind('/').map_or(0, |at| at + 1);
    let named = folder.get(start..).and_then(|name| numbered(name, &DISCS));
    let Some((before, disc)) = named else {
        return (folder, None);
    };
    let end = if before.is_empty() {
        start.saturating_sub(1)
    } else {
        start + before.len()
    };
    match folder.get(..end) {
        Some(shared) if !shared.is_empty() => (shared, Some(disc)),
        Some(_) | None => (folder, None),
    }
}

pub(super) fn piece(name: &str) -> Option<(String, u32)> {
    let (name, number) = one_of_many(name).or_else(|| numbered(name, &PIECES))?;
    (!name.is_empty()).then(|| (name.to_lowercase(), number))
}

pub(super) fn without_disc(album: &str) -> String {
    let name = numbered(album, &DISCS).map_or(album, |(name, _)| name);
    let name = if name.is_empty() { album } else { name };
    name.to_lowercase()
}
