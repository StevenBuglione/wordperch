use unicode_general_category::{GeneralCategory, get_general_category};

pub const MAX_TITLE: usize = 200;
const MAX_TAG: usize = 512;
const TAGS: &[&str] = &[
    "a", "b", "big", "br", "cite", "code", "div", "em", "font", "h1", "h2", "h3", "h4", "h5", "h6", "i", "img", "p",
    "s", "script", "small", "span", "strong", "style", "sub", "sup", "svg", "tt", "u",
];

pub(super) fn clean(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut units = 0;
    let mut space = false;
    let mut rest = raw;
    while let Some(c) = rest.chars().next() {
        rest = rest.get(c.len_utf8()..).unwrap_or_default();
        if c == '<'
            && let Some((length, breaks)) = tag(rest)
        {
            rest = rest.get(length..).unwrap_or_default();
            space |= breaks && !out.is_empty();
            continue;
        }
        if c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if hidden(c) {
            continue;
        }
        let width = c.len_utf16() + usize::from(space);
        if units + width > MAX_TITLE {
            break;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
        units += width;
    }
    out.chars().any(char::is_alphanumeric).then_some(out)
}

fn tag(rest: &str) -> Option<(usize, bool)> {
    let name = rest.strip_prefix('/').unwrap_or(rest);
    let end = name.find(|c: char| !c.is_ascii_alphanumeric())?;
    let after = name.get(end..)?;
    let tag = name.get(..end)?.to_ascii_lowercase();
    let closes = after.starts_with(['>', '/']) || after.starts_with(char::is_whitespace);
    if !TAGS.contains(&tag.as_str()) || !closes {
        return None;
    }
    let close = after.bytes().take(MAX_TAG).position(|b| b == b'>')?;
    let breaks = matches!(tag.as_str(), "br" | "div" | "p");
    Some((rest.len() - after.len() + close + 1, breaks))
}

fn hidden(c: char) -> bool {
    let shown = matches!(
        c,
        '\u{200c}' | '\u{200d}' | '\u{600}'..='\u{605}' | '\u{6dd}' | '\u{70f}' | '\u{8e2}'
    );
    matches!(
        get_general_category(c),
        GeneralCategory::Control | GeneralCategory::Format
    ) && !shown
}

pub(super) fn is_file_name(title: &str, href: &str) -> bool {
    let name = href.rsplit('/').next().unwrap_or(href);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let made = title.contains('_')
        || (title.contains(|c: char| c.is_ascii_digit()) && title.contains(|c: char| c.is_alphabetic()));
    let extension = title
        .rsplit_once('.')
        .is_some_and(|(_, e)| matches!(e.to_ascii_lowercase().as_str(), "xhtml" | "html" | "htm" | "xml"));
    title.eq_ignore_ascii_case(name) || extension && !title.contains(' ') || made && title.eq_ignore_ascii_case(stem)
}
