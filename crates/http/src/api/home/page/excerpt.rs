use wordperch_core::utf16;

pub(super) fn last_line(body: &str) -> Option<String> {
    utf16::lines(body)
        .into_iter()
        .rev()
        .find(|l| !utf16::is_blank(l))
        .map(str::to_owned)
}

pub(super) fn study_title(body: &str) -> String {
    let first = utf16::lines(body).first().map_or("", |l| utf16::trim(l));
    let first = utf16::trim(first.strip_prefix('#').unwrap_or(first));
    utf16::take(if first.is_empty() { "Study note" } else { first }, 80).into_owned()
}
