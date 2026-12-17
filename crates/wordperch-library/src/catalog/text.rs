//! The catalogue's text rules (Kotlin `Catalog.kt` companion and top level): how a title reads, sorts and loses its
//! series tag, what counts as a summary or a genre, and a book's format.
//!
//! Kotlin's regular expressions use Java's defaults: `\s`, `\d` and `\w` are ASCII, `(?i)` folds ASCII only, and
//! Java 17's `\b` sits beside a letter, a digit or `_`. Lengths and cuts count UTF-16 units. Each rule is written out
//! with those meanings.

use std::sync::LazyLock;

use regex::Regex;
use wordperch_domain::{java, kotlin};

/// How much of a title orders a shelf (`SORT_KEY_CHARS`).
pub const SORT_KEY_CHARS: usize = 80;
/// The chapter key of a series' only book (`WHOLE_SERIES`): such a book stands for its whole series.
pub const WHOLE_SERIES: &str = "0";
/// Raised when the way books are read from the library changes, so the next sync reads every series again.
pub const FORMAT: i32 = 7;
/// The files WordPerch reads (`READABLE_FORMATS`).
pub const READABLE_FORMATS: [&str; 10] = [
    ".epub", ".pdf", ".cbz", ".cb7", ".cbr", ".zip", ".7z", ".rar", ".kepub", ".fb2",
];
/// The longest upstream ID (`MAX_UPSTREAM_ID`).
pub const MAX_UPSTREAM_ID: usize = 256;

/// Java's `\s`.
pub fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// Java's `\w`.
fn java_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Java 17's word character for `\b`: a letter, a decimal digit or `_`.
fn boundary_word(c: char) -> bool {
    c == '_' || kotlin::is_letter_or_digit(c)
}

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|_| unreachable!("a fixed pattern"))
}

/// `upstreamId`: an ID a provider names something with, within reason; `None` breaks the contract.
pub fn upstream_id(id: &str) -> Option<&str> {
    let length = kotlin::utf16_len(id);
    (length > 0 && length <= MAX_UPSTREAM_ID && !id.chars().any(kotlin::is_iso_control)).then_some(id)
}

/// Whether any UTF-16 unit of `text` is a letter (`any(Char::isLetter)`): half a surrogate pair is not.
pub fn has_letter(text: &str) -> bool {
    text.encode_utf16().any(kotlin::unit_is_letter)
}

/// `readerTitle`: no leading "(1999) ", and "Dune--The Heir" as "Dune: The Heir".
pub fn reader_title(name: &str) -> String {
    let dated = without_year(name);
    let joined = joined_dashes(dated);
    if kotlin::is_blank(&joined) {
        name.to_owned()
    } else {
        joined
    }
}

/// `replaceFirst(Regex("^\\(\\d{4}\\)\\s+"), "")`.
fn without_year(name: &str) -> &str {
    let bytes = name.as_bytes();
    if bytes.len() >= 7
        && bytes[0] == b'('
        && bytes[1..5].iter().all(u8::is_ascii_digit)
        && bytes[5] == b')'
        && java_space(char::from(bytes[6]))
    {
        name[6..].trim_start_matches(java_space)
    } else {
        name
    }
}

/// `replace(Regex("(?<=\\w)\\s*-{2,}\\s*(?=\\w)"), ": ")`.
fn joined_dashes(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if i > 0 && java_word(chars[i - 1]) {
            let mut j = i;
            while j < chars.len() && java_space(chars[j]) {
                j += 1;
            }
            let dashes = j;
            while j < chars.len() && chars[j] == '-' {
                j += 1;
            }
            if j - dashes >= 2 {
                while j < chars.len() && java_space(chars[j]) {
                    j += 1;
                }
                if j < chars.len() && java_word(chars[j]) {
                    out.push_str(": ");
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `sortKey`: lower case, trimmed, without a leading article, at most [`SORT_KEY_CHARS`] UTF-16 units.
pub fn sort_key(title: &str) -> String {
    let lower = title.to_lowercase();
    let trimmed = kotlin::trim(&lower);
    let mut rest = trimmed;
    for article in ["the", "an", "a"] {
        if let Some(after) = trimmed.strip_prefix(article)
            && after.starts_with(java_space)
        {
            rest = after.trim_start_matches(java_space);
            break;
        }
    }
    kotlin::take(rest, SORT_KEY_CHARS).into_owned()
}

/// `formatNumber`: a whole number without its `.0`, else as Java writes a double.
pub fn format_number(n: f64) -> String {
    if n % 1.0 == 0.0 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Kotlin's Double.toLong() saturates the same way"
        )]
        let whole = n as i64;
        whole.to_string()
    } else {
        java::double_to_string(n)
    }
}

/// `formatOf`: "epub", "pdf" or "comic" from the files' extensions, the first that reads.
pub fn format_of(extensions: &[String]) -> Option<&'static str> {
    extensions.iter().find_map(|ext| match ext.to_lowercase().as_str() {
        ".epub" | ".kepub" | ".fb2" => Some("epub"),
        ".pdf" => Some("pdf"),
        other if READABLE_FORMATS.contains(&other) => Some("comic"),
        _ => None,
    })
}

/// Whether a book can be read here: no files listed, or one of them in [`READABLE_FORMATS`].
pub fn readable(extensions: &[String]) -> bool {
    extensions.is_empty()
        || extensions
            .iter()
            .any(|e| READABLE_FORMATS.contains(&e.to_lowercase().as_str()))
}

/// `genreName`: a genre worth showing, its first letter upper-cased; not a hashtag stub or a placeholder.
pub fn genre_name(raw: &str) -> Option<String> {
    let trimmed = kotlin::trim(raw);
    if trimmed.starts_with('#') || !has_letter(trimmed) {
        return None;
    }
    let lower = trimmed.to_lowercase();
    if ["genre", "genres", "tag", "tags", "unknown", "general"].contains(&lower.as_str()) {
        return None;
    }
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    let mut upper = first.to_uppercase();
    // `Char.uppercaseChar` maps one UTF-16 unit to one: a letter outside the BMP, or one whose upper case is longer,
    // stays as it is.
    let mapped = match (upper.next(), upper.next()) {
        (Some(single), None) if first.len_utf16() == 1 && single.len_utf16() == 1 => single,
        _ => first,
    };
    Some(format!("{mapped}{}", chars.as_str()))
}

static TAGS: LazyLock<Regex> = LazyLock::new(|| compile(r"<[^>]+>"));
static FOOTNOTES: LazyLock<Regex> = LazyLock::new(|| compile(r"\[[0-9]+\]:[ \t\n\x0B\x0C\r]*[^ \t\n\x0B\x0C\r]+"));
static REFERENCES: LazyLock<Regex> = LazyLock::new(|| compile(r"\[[^\]]*\]\[[0-9]+\]"));
static LINKS: LazyLock<Regex> = LazyLock::new(|| compile(r"\(?https?://[^ \t\n\x0B\x0C\r]+\)?"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| compile(r"[ \t\n\x0B\x0C\r]+"));
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    compile(&format!(
        r"^(?:{}|{}|{}|{})[ \t\n\x0B\x0C\r]*:[ \t\n\x0B\x0C\r]*",
        ascii_ci("summary"),
        ascii_ci("description"),
        ascii_ci("synopsis"),
        ascii_ci("blurb")
    ))
});

/// A pattern matching `word` with ASCII case folded, as Java's `(?i)` does.
fn ascii_ci(word: &str) -> String {
    word.chars()
        .map(|c| {
            if c.is_ascii_alphabetic() {
                format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase())
            } else {
                regex::escape(&c.to_string())
            }
        })
        .collect()
}

/// `plainText`: HTML and link debris gone, entities read, spaces folded, a leading label dropped, at most 2000 units.
pub fn plain_text(html: &str) -> String {
    let text = TAGS.replace_all(html, " ");
    let text = FOOTNOTES.replace_all(&text, " ");
    let text = REFERENCES.replace_all(&text, "");
    let text = LINKS.replace_all(&text, " ");
    let text = text
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    let text = SPACES.replace_all(&text, " ");
    let text = kotlin::trim(&text);
    let text = LABEL.replace(text, "");
    kotlin::take(&text, 2000).into_owned()
}

/// A summary worth keeping: the plain text, when it is at least 60 units long ("book by J. K. Rowling" isn't).
pub fn summary(raw: &str) -> Option<String> {
    let text = plain_text(raw);
    (kotlin::utf16_len(&text) >= 60).then_some(text)
}

static BRACKETED: LazyLock<Regex> = LazyLock::new(|| compile(r"[ \t\n\x0B\x0C\r]*[(\[]([^()\[\]]*)[)\]]$"));
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| {
    compile(&format!(
        r"(?:{}|{}|{}|{}\.?|{})[ \t\n\x0B\x0C\r]*[0-9]|#[ \t\n\x0B\x0C\r]*[0-9]",
        ascii_ci("book"),
        ascii_ci("series"),
        ascii_ci("trilogy"),
        ascii_ci("vol"),
        ascii_ci("volume")
    ))
});
static BARE_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    compile(&format!(
        r"^(?:{}(?:{})?\.?|{}|{})?[ \t\n\x0B\x0C\r]*[0-9.]+$",
        ascii_ci("vol"),
        ascii_ci("ume"),
        ascii_ci("book"),
        ascii_ci("chapter")
    ))
});

/// Whether a match of [`NUMBERED`] that starts at `at` has Java's `\b` before its keyword (`#` needs none).
fn numbered(text: &str) -> bool {
    let mut from = 0;
    while let Some(m) = NUMBERED.find_at(text, from) {
        let keyword = !m.as_str().starts_with('#');
        let before = text[..m.start()].chars().next_back();
        if !keyword || !before.is_some_and(boundary_word) {
            return true;
        }
        from = m.start() + m.as_str().chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Whether "novel" stands as a word in `text`, ASCII case folded.
fn names_novel(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.windows(5).enumerate().any(|(i, w)| {
        w.iter().zip("novel".chars()).all(|(a, b)| a.to_ascii_lowercase() == b)
            && (i == 0 || !boundary_word(chars[i - 1]))
            && chars.get(i + 5).is_none_or(|c| !boundary_word(*c))
    })
}

/// Where `(?i):\s*an?\s+([^:]*\bnovel\b[^:]*)$` matches in `t`, if it does: only at its last colon.
fn novel_tail(t: &str) -> Option<usize> {
    let at = t.rfind(':')?;
    let rest = t[at + 1..].trim_start_matches(java_space);
    let rest = rest.strip_prefix(['a', 'A'])?;
    let after = |r: &str| -> bool { r.starts_with(java_space) && names_novel(r.trim_start_matches(java_space)) };
    let plain = after(rest);
    let with_n = rest.strip_prefix(['n', 'N']).is_some_and(after);
    (plain || with_n).then_some(at)
}

/// `seriesSuffixFree`: a book's title without the series tag its file often adds.
pub fn series_suffix_free(title: &str, series: &str) -> String {
    let lower = series.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(kotlin::is_letter(c) || kotlin::is_number(c)))
        .filter(|w| kotlin::utf16_len(w) > 2 && *w != "the" && *w != "and")
        .collect();
    let names = |part: &str| -> bool {
        let part = part.to_lowercase();
        !words.is_empty() && words.iter().filter(|w| part.contains(**w)).count() * 2 >= words.len()
    };
    let mut t = kotlin::trim(title).to_owned();
    if let Some(m) = BRACKETED.captures(&t) {
        let whole = m.get(0).map_or(0..0, |g| g.range());
        let inside = m.get(1).map_or("", |g| g.as_str());
        if names(inside) || numbered(inside) {
            let mut cut = t.clone();
            cut.replace_range(whole, "");
            kotlin::trim(&cut).clone_into(&mut t);
        }
    }
    if let Some(at) = novel_tail(&t)
        && at > 0
    {
        let kept = kotlin::trim(&t[..at]).to_owned();
        t = kept;
    }
    if kotlin::is_blank(&t) { title.to_owned() } else { t }
}

/// A book's own title when it is one, not a bare number such as "Vol. 3" (`storeBooks`).
pub fn own_title(candidate: &str) -> Option<&str> {
    let t = kotlin::trim(candidate);
    (has_letter(t) && !BARE_NUMBER.is_match(t)).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_read_as_a_reader_writes_them() {
        assert_eq!(reader_title("(1999) Dune--The Heir"), "Dune: The Heir");
        assert_eq!(reader_title("Dune -- The Heir"), "Dune: The Heir");
        assert_eq!(reader_title("Dune - The Heir"), "Dune - The Heir");
        assert_eq!(reader_title("a-- -b"), "a-- -b");
        assert_eq!(reader_title("(1999)"), "(1999)");
        assert_eq!(reader_title("(1999) "), "(1999) ");
    }

    #[test]
    fn sort_keys_drop_one_article() {
        assert_eq!(sort_key("  The Hobbit "), "hobbit");
        assert_eq!(sort_key("An Echo"), "echo");
        assert_eq!(sort_key("Theory"), "theory");
        assert_eq!(sort_key("A"), "a");
        assert_eq!(kotlin::utf16_len(&sort_key(&"x".repeat(100))), 80);
    }

    #[test]
    fn series_tags_come_off_titles() {
        assert_eq!(
            series_suffix_free("Grave Peril (The Dresden Files, Book 3)", "The Dresden Files"),
            "Grave Peril"
        );
        assert_eq!(
            series_suffix_free("Still Life: A Chief Inspector Gamache Novel", "Gamache"),
            "Still Life"
        );
        assert_eq!(series_suffix_free("Storm Front (book 1)", "Other"), "Storm Front");
        assert_eq!(
            series_suffix_free("Storm Front (Notebook 1)", "Other"),
            "Storm Front (Notebook 1)"
        );
        assert_eq!(series_suffix_free("(Book 1)", "Other"), "(Book 1)");
        assert_eq!(series_suffix_free("Novel: a novel", "x"), "Novel");
    }

    #[test]
    fn summaries_are_plain_text() {
        assert_eq!(
            plain_text("<p>Summary: A &amp; B [1]: http://x.y [see][2] (https://a.b) end</p>"),
            "A & B end"
        );
        assert_eq!(summary("short"), None);
    }

    #[test]
    fn genres_and_formats() {
        assert_eq!(genre_name(" fantasy "), Some("Fantasy".into()));
        assert_eq!(genre_name("#genre"), None);
        assert_eq!(genre_name("Unknown"), None);
        assert_eq!(genre_name("ßtraße"), Some("ßtraße".into()));
        assert_eq!(format_of(&[".TXT".into(), ".CBZ".into()]), Some("comic"));
        assert_eq!(format_of(&[".kepub".into()]), Some("epub"));
        assert!(readable(&[]));
        assert!(!readable(&[".mobi".into()]));
        assert_eq!(format_number(3.0), "3");
        assert_eq!(format_number(1.5), "1.5");
    }

    #[test]
    fn bare_numbers_are_not_titles() {
        assert_eq!(own_title(" Vol. 3 "), None);
        assert_eq!(own_title("Chapter 12"), None);
        assert_eq!(own_title("12"), None);
        assert_eq!(own_title(" The Hobbit "), Some("The Hobbit"));
    }
}
