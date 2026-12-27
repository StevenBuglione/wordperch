use wordperch_content::film::{Line, MOST_LINES};

use super::bytes::Source;
use super::{LONGEST_MS, letters, spoken};

const LARGEST_FILE: u64 = 4 << 20;
const SIGNS: [(&str, &str); 6] = [
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&nbsp;", " "),
    ("&lrm;", ""),
    ("&rlm;", ""),
    ("&amp;", "&"),
];

fn moment(text: &str) -> Option<u64> {
    let (clock, rest) = text.trim().split_once([',', '.']).unwrap_or((text.trim(), "0"));
    let parts: Vec<&str> = clock.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let number = |text: &str| {
        let digits = (1..=4).contains(&text.len()) && text.bytes().all(|one| one.is_ascii_digit());
        digits.then(|| text.parse::<u64>().ok()).flatten()
    };
    let mut seconds = 0;
    for part in parts {
        seconds = seconds * 60 + number(part.trim())?;
    }
    let thousandths = number(rest.get(..3).unwrap_or(rest))?;
    let scale = [100, 10, 1].get(rest.len().min(3).checked_sub(1)?)?;
    let at = seconds * 1_000 + thousandths * scale;
    (at <= LONGEST_MS).then_some(at)
}

fn times(row: &str) -> Option<(u64, u64)> {
    let (start, rest) = row.split_once("-->")?;
    let end = rest.split_whitespace().next()?;
    let (start, end) = (moment(start)?, moment(end)?);
    Some((start, end))
}

fn without(text: &str, open: char, close: char, marks: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(open) {
        out.push_str(before);
        let mark = after.chars().next().is_some_and(&marks);
        match after.split_once(close).filter(|_| mark) {
            Some((_, later)) => rest = later,
            None => {
                out.push(open);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn plain(text: &str) -> String {
    let text = without(text, '{', '}', |letter| letter == '\\');
    let text = without(&text, '<', '>', |letter| {
        letter == '/' || letter.is_ascii_alphanumeric()
    });
    let signs = SIGNS.iter();
    signs.fold(text, |text, (sign, letter)| text.replace(sign, letter))
}

fn parted(text: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut now: Option<((u64, u64), Vec<&str>)> = None;
    let mut keep = |said: Option<((u64, u64), Vec<&str>)>| {
        let Some(((start_ms, end_ms), rows)) = said else {
            return;
        };
        if let Some(text) = spoken(&plain(&rows.join("\n"))).filter(|_| start_ms < end_ms) {
            lines.push(Line { start_ms, end_ms, text });
        }
    };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    for row in text.lines().map(str::trim) {
        if let Some(times) = times(row) {
            if let Some((_, rows)) = &mut now
                && rows
                    .last()
                    .is_some_and(|last| last.bytes().all(|one| one.is_ascii_digit()))
            {
                rows.pop();
            }
            keep(now.replace((times, Vec::new())));
        } else if row.is_empty() {
            if now.as_ref().is_some_and(|(_, rows)| !rows.is_empty()) {
                keep(now.take());
            }
        } else if let Some((_, rows)) = &mut now {
            rows.push(row);
        }
    }
    keep(now);
    lines.sort_by_key(|line| line.start_ms);
    lines.truncate(MOST_LINES);
    lines
}

pub(super) fn lines(source: &mut Source, language: Option<&str>) -> Option<Vec<Line>> {
    let size = source.size();
    let bytes = source.at(0, size).filter(|_| size <= LARGEST_FILE)?;
    Some(parted(&letters::text(&bytes, language)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Vec<(u64, u64, String)> {
        let lines = parted(text).into_iter();
        lines.map(|line| (line.start_ms, line.end_ms, line.text)).collect()
    }

    fn line(start: u64, end: u64, text: &str) -> (u64, u64, String) {
        (start, end, text.to_owned())
    }

    #[test]
    fn subrip_becomes_plain_lines_in_order() {
        let text = "1\r\n00:00:05,000 --> 00:00:07,250\r\n<i>Is that</i>\r\nthe {\\an8}ferry?\r\n\r\n\
            2\r\n00:00:01,000 --> 00:00:02,5 X1:10\r\n<font color=\"#fff\">Look.</font>\r\n\r\n\
            3\r\n01:00:00,000 --> 01:00:01,000\r\n\r\n";
        assert_eq!(
            said(text),
            [line(1_000, 2_500, "Look."), line(5_000, 7_250, "Is that\nthe ferry?")]
        );
    }

    #[test]
    fn webvtt_loses_its_notes_styles_and_marks() {
        let text = "WEBVTT - made here\n\nSTYLE\n::cue { color: red }\n\nNOTE\nnothing to say\n\n\
            first\n00:01.000 --> 00:02.000 align:start\n<v Keeper>Salt &amp; light, <00:01.500>&lt;always&gt;\n\n\
            100:00:00.000 --> 100:00:01.000\ntoo late";
        assert_eq!(said(text), [line(1_000, 2_000, "Salt & light, <always>")]);
    }

    #[test]
    fn a_careless_file_still_gives_its_lines() {
        let text = "1\n00:00:01,000 --> 00:00:02,000\nFirst\n2\n00:00:03,000 --> 00:00:04,000\n\nSecond < third\n\
            \n3\n00:00:06,000 --> 00:00:05,000\nbackwards\n\nnonsense --> more\n5 - 3 = 2";
        assert_eq!(
            said(text),
            [line(1_000, 2_000, "First"), line(3_000, 4_000, "Second < third")]
        );
    }
}
