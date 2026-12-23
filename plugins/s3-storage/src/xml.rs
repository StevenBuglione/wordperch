pub(crate) fn text(element: &str, name: &str) -> Option<String> {
    let (_, rest) = element.split_once(&format!("<{name}>"))?;
    let (inner, _) = rest.split_once(&format!("</{name}>"))?;
    Some(unescaped(inner))
}

pub(crate) fn every<'a>(document: &'a str, name: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{name}>"), format!("</{name}>"));
    document
        .split(&open)
        .skip(1)
        .filter_map(|rest| rest.split_once(&close).map(|(inner, _)| inner))
        .collect()
}

pub(crate) fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        let named = after
            .split_once(';')
            .and_then(|(name, left)| Some((entity(name)?, left)));
        if let Some((letter, left)) = named {
            out.push(letter);
            rest = left;
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

pub(crate) fn seconds(written: &str) -> Option<i64> {
    let (date, time) = written.split_once('T')?;
    let numbers =
        |text: &str, mark: char| -> Option<Vec<i64>> { text.split(mark).map(|part| part.parse().ok()).collect() };
    let date = numbers(date, '-')?;
    let time = numbers(time.get(..8)?, ':')?;
    let ([year, month, day], [hour, minute, second]) = (date.as_slice(), time.as_slice()) else {
        return None;
    };
    if !(1..=12).contains(month) || !(1970..=9999).contains(year) {
        return None;
    }
    let (shifted, moved) = if *month > 2 {
        (*year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * shifted + shifted / 4 - shifted / 100 + shifted / 400 + (153 * moved + 2) / 5 + day - 719_469;
    Some(((days * 24 + hour) * 60 + minute) * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::{escaped, every, seconds, text};

    #[test]
    fn a_list_is_read() {
        let list = "<?xml version=\"1.0\"?><List xmlns=\"x\"><Contents><Key>a&amp;b</Key><ETag>&quot;1&#34;</ETag></Contents>\
                    <Contents><Key>c</Key></Contents><Contents><Key>cut";
        let found = every(list, "Contents");
        assert_eq!(found.len(), 2);
        assert_eq!(text(found[0], "Key").as_deref(), Some("a&b"));
        assert_eq!(text(found[0], "ETag").as_deref(), Some("\"1\""));
        assert_eq!(text(found[1], "ETag"), None);
        assert_eq!(
            text(&format!("<T>{}</T>", escaped("<&\">;")), "T").as_deref(),
            Some("<&\">;")
        );
        assert_eq!(
            text("<T>a & b &odd; &#xZ;</T>", "T").as_deref(),
            Some("a & b &odd; &#xZ;")
        );
    }

    #[test]
    fn a_time_is_read() {
        assert_eq!(seconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(seconds("2024-02-29T12:30:15Z"), Some(1_709_209_815));
        assert_eq!(seconds("2026-12-23T00:00:00.000Z"), Some(1_797_984_000));
        for odd in [
            "",
            "yesterday",
            "2026-13-01T00:00:00Z",
            "2026-12-23T00:00",
            "2026-12-23",
        ] {
            assert_eq!(seconds(odd), None, "{odd}");
        }
    }
}
