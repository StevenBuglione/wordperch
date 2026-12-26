pub(super) fn measured(text: &[u8]) -> (i64, i64) {
    let trimmed = to_the_end(trim(text));
    let words = match characters(trimmed) {
        0 => 0,
        _ => 1 + gaps(trimmed),
    };
    (characters(to_the_end(text)), words)
}

fn trim(text: &[u8]) -> &[u8] {
    let blank = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\n' | b'\r');
    let start = text.iter().position(|byte| !blank(byte)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|byte| !blank(byte))
        .map_or(start, |last| last + 1);
    text.get(start..end).unwrap_or_default()
}

fn to_the_end(text: &[u8]) -> &[u8] {
    text.split(|byte| *byte == 0).next().unwrap_or_default()
}

fn characters(text: &[u8]) -> i64 {
    total(text, |byte| u32::from(byte & 0xC0 != 0x80))
}

fn gaps(text: &[u8]) -> i64 {
    total(text, |byte| {
        u32::from(byte == b' ') + u32::from(byte == b'\n') + u32::from(byte == b'\t')
    })
}

fn total(text: &[u8], one: impl Fn(u8) -> u32) -> i64 {
    text.chunks(1 << 16)
        .map(|part| i64::from(part.iter().map(|byte| one(*byte)).sum::<u32>()))
        .sum()
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::measured;

    const AS_BEFORE: &str = "SELECT LENGTH(text),
        CASE WHEN LENGTH(t) = 0 THEN 0 ELSE 1 + LENGTH(t) - LENGTH(REPLACE(REPLACE(REPLACE(t, ' ', ''), char(10), ''), char(9), '')) END
        FROM (SELECT ?1 AS text, TRIM(?1, ' ' || char(9) || char(10) || char(13)) AS t)";

    #[test]
    fn a_text_measures_what_the_database_measured() {
        let db = Connection::open_in_memory().unwrap();
        let long = "Long  ago, in \u{201c}Longbourn\u{201d}\n\n".repeat(9_000);
        for text in [
            "",
            " ",
            "\r\n\t ",
            "one",
            " one two ",
            "one\r\ntwo\tthree  four\n",
            "caf\u{e9} \u{1f600} \u{4e00}\u{4e8c}\u{a0}x\u{2003}y",
            "\u{1f600}",
            "before\0after more words",
            " \0 ",
            "\0",
            "end \0",
            &long,
        ] {
            let before: (i64, i64) = db
                .query_row(AS_BEFORE, [text], |row| Ok((row.get(0)?, row.get(1)?)))
                .unwrap();
            assert_eq!(
                measured(text.as_bytes()),
                before,
                "{:?}",
                text.get(..text.len().min(40))
            );
        }
    }
}
