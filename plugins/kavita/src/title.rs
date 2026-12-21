use crate::is_text_whitespace;
const fn java_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

const fn java_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[must_use]
pub(crate) fn book_title(name: &str) -> String {
    let titled = joined(without_year(name));
    if titled.chars().all(is_text_whitespace) {
        name.to_owned()
    } else {
        titled
    }
}

fn without_year(name: &str) -> &str {
    if let [b'(', year @ .., b')', space] = name.as_bytes().get(..7).unwrap_or_default()
        && year.iter().all(u8::is_ascii_digit)
        && java_space(*space)
    {
        return name[6..].trim_start_matches(|c: char| c.is_ascii() && u8::try_from(c).is_ok_and(java_space));
    }
    name
}

fn joined(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i) = (0, 1);
    while i < b.len() {
        if b.get(i - 1).copied().is_some_and(java_word)
            && let Some(end) = dash_run(b, i)
        {
            out.push_str(&text[copied..i]);
            out.push_str(": ");
            copied = end;
            i = end;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

fn dash_run(b: &[u8], start: usize) -> Option<usize> {
    let skip = |mut j: usize, f: fn(u8) -> bool| {
        while b.get(j).copied().is_some_and(f) {
            j += 1;
        }
        j
    };
    let dashes = skip(start, java_space);
    let after = skip(dashes, |c| c == b'-');
    if after - dashes < 2 {
        return None;
    }
    let end = skip(after, java_space);
    b.get(end).copied().is_some_and(java_word).then_some(end)
}
