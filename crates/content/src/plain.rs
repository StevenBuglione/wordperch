use std::sync::LazyLock;

use regex::Regex;
use wordperch_core::utf16::utf16_len;

#[expect(clippy::unwrap_used, reason = "the patterns are constants that the tests compile")]
fn pattern(text: &str) -> Regex {
    Regex::new(text).unwrap()
}

static HIDDEN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?is)<!--.*?-->|<script\b.*?</script\s*>|<style\b.*?</style\s*>"));
static BREAK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)<br\s*/?>|</?(?:p|div|li|ul|ol|tr|table|blockquote|h[1-6])\b[^>]*>"));
static TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"</?[A-Za-z][^<>]*>"));
static ENTITY: LazyLock<Regex> = LazyLock::new(|| pattern(r"&(#[0-9]{1,7}|#[xX][0-9A-Fa-f]{1,6}|[A-Za-z]{2,8});"));
static MARKDOWN_PICTURE: LazyLock<Regex> = LazyLock::new(|| pattern(r"!\[[^\]\n]*\]\([^)\n]*\)"));
static MARKDOWN_LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[([^\]\n]*)\]\([^)\n]*\)"));
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)[(<]?\b(?:https?://|www\.)[^\s<>()]+[)>]?"));

fn named(entity: &str) -> Option<char> {
    if let Some(number) = entity.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "hellip" => '…',
        "eacute" => 'é',
        "egrave" => 'è',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "auml" => 'ä',
        "ccedil" => 'ç',
        _ => return None,
    })
}

fn without_tags(text: &str) -> String {
    let text = HIDDEN.replace_all(text, "");
    let text = BREAK.replace_all(&text, "\n");
    TAG.replace_all(&text, "").into_owned()
}

const fn unseen(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fffc}')
}

fn paragraphs(text: &str) -> String {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .map(|line| {
            let seen: String = line
                .chars()
                .filter(|c| !unseen(*c) && (c.is_whitespace() || !c.is_control()))
                .collect();
            seen.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn shortened(text: String, most: usize) -> String {
    if utf16_len(&text) <= most {
        return text;
    }
    let mut used = 1;
    let end = text
        .char_indices()
        .find(|(_, c)| {
            used += c.len_utf16();
            used > most
        })
        .map_or(text.len(), |(at, _)| at);
    let cut = text.get(..end).unwrap_or_default();
    let sentence = [". ", "! ", "? ", ".\n", "!\n", "?\n"]
        .iter()
        .filter_map(|stop| cut.rfind(stop))
        .max()
        .filter(|at| *at > cut.len() / 2);
    if let Some(at) = sentence {
        return cut.get(..=at).unwrap_or_default().to_owned();
    }
    let word = cut.rfind(char::is_whitespace).unwrap_or(cut.len());
    format!("{}…", cut.get(..word).unwrap_or_default().trim_end())
}

#[must_use]
pub fn plain(text: &str, most: usize) -> Option<String> {
    let text = without_tags(text);
    let text = ENTITY.replace_all(&text, |found: &regex::Captures<'_>| {
        named(&found[1]).map_or_else(|| found[0].to_owned(), String::from)
    });
    let text = without_tags(&text);
    let text = MARKDOWN_PICTURE.replace_all(&text, "");
    let text = MARKDOWN_LINK.replace_all(&text, "$1");
    let text = ADDRESS.replace_all(&text, "");
    let text = shortened(paragraphs(&text), most);
    text.chars().any(char::is_alphanumeric).then_some(text)
}

#[must_use]
pub fn line(text: &str, most: usize) -> Option<String> {
    let text = plain(text, usize::MAX)?;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(line.chars().take(most).collect::<String>().trim_end().to_owned()).filter(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONGEST: usize = 4000;

    fn plain(text: &str) -> Option<String> {
        super::plain(text, LONGEST)
    }

    #[test]
    fn keeps_words_and_paragraphs_and_nothing_else() {
        let html = "<p>Jane &amp; <b>Cassandra</b> wrote.</p><script>steal()</script><p>See <a href=\"https://x.example\">more</a><br>here.</p>";
        assert_eq!(
            plain(html).as_deref(),
            Some("Jane & Cassandra wrote.\n\nSee more\n\nhere.")
        );
        assert_eq!(
            plain("A [writer](https://x.example/a) of ![pic](b.png)tales (https://x.example/c).").as_deref(),
            Some("A writer of tales .")
        );
        assert_eq!(
            plain("&lt;img src=x onerror=run()&gt;Hidden").as_deref(),
            Some("Hidden")
        );
        assert_eq!(plain("Born \u{202e}1775\u{200b}\u{7}").as_deref(), Some("Born 1775"));
        assert_eq!(plain("1 < 2 and 3 > 2").as_deref(), Some("1 < 2 and 3 > 2"));
        for nothing in ["", " \n ", "<p></p>", "https://x.example", "..."] {
            assert_eq!(plain(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn a_line_is_one_short_line() {
        assert_eq!(line("<b>Jane</b>\n Austen ", 40).as_deref(), Some("Jane Austen"));
        assert_eq!(line("Jane Austen", 5).as_deref(), Some("Jane"));
        assert_eq!(line(" - ", 5), None);
    }

    #[test]
    fn a_long_text_ends_with_a_sentence_or_a_word() {
        let sentences = plain(&"She wrote a book. ".repeat(400)).unwrap();
        assert!(utf16_len(&sentences) <= LONGEST && sentences.ends_with("a book."));
        let words = plain(&"word ".repeat(2000)).unwrap();
        assert!(utf16_len(&words) <= LONGEST && words.ends_with("word…"));
        let one = plain(&"😀a".repeat(4000)).unwrap();
        assert!(utf16_len(&one) <= LONGEST);
    }
}
