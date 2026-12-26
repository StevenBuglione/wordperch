use wordperch_content::audiobook::LONGEST_ABOUT;

const NAMED: [(&str, &str); 6] = [
    ("&nbsp;", " "),
    ("&quot;", "\""),
    ("&#39;", "'"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&amp;", "&"),
];
const BREAKS: [&str; 6] = ["br", "p", "/p", "/div", "/li", "/h3"];

fn tag(rest: &str) -> Option<(&str, usize)> {
    let inner = rest.strip_prefix('<')?;
    let named = inner.strip_prefix('/').unwrap_or(inner);
    if !named.starts_with(|first: char| first.is_ascii_alphabetic()) {
        return None;
    }
    let end = inner.find('>')?;
    let name = inner.get(..end)?.split_whitespace().next()?;
    Some((name.trim_end_matches('/'), end.saturating_add(2)))
}

fn without_markup(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('<') {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let taken = if let Some((name, length)) = tag(from) {
            if BREAKS.contains(&name.to_ascii_lowercase().as_str()) {
                out.push('\n');
            }
            length
        } else {
            out.push('<');
            1
        };
        rest = from.get(taken..).unwrap_or_default();
    }
    out.push_str(rest);
    NAMED.iter().fold(out, |text, (name, sign)| text.replace(name, sign))
}

pub(super) fn plain(value: &str) -> Option<String> {
    let text = without_markup(&value.replace("\r\n", "\n"));
    let mut lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = line.replace(char::is_control, " ");
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(line);
        }
    }
    let whole: String = lines.join("\n").chars().take(LONGEST_ABOUT).collect();
    let whole = whole.trim();
    (!whole.is_empty()).then(|| whole.to_owned())
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn a_description_loses_its_markup_and_keeps_its_paragraphs() {
        let told = "<p>Kay <b>rows</b> home.</p><p>Fish &amp; fog<br/>follow.</p>";
        assert_eq!(plain(told).as_deref(), Some("Kay rows home.\n\nFish & fog\nfollow."));
    }

    #[test]
    fn a_sign_that_is_no_tag_stays() {
        assert_eq!(
            plain("Ages 3 < 5 and <3 always").as_deref(),
            Some("Ages 3 < 5 and <3 always")
        );
        assert_eq!(plain("Half a <b").as_deref(), Some("Half a <b"));
        assert_eq!(plain("&amp;lt;").as_deref(), Some("&lt;"));
    }

    #[test]
    fn blank_lines_are_not_piled_up_and_nothing_is_nothing() {
        assert_eq!(plain("One\r\n\r\n\r\n\tTwo ").as_deref(), Some("One\n\nTwo"));
        assert_eq!(plain("<p> </p>"), None);
    }
}
