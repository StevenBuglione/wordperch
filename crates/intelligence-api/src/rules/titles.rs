use wordperch_core::utf16;

pub const UNTITLED: &str = "New conversation";
pub const NO_ANSWER: &str = "No answer yet";
pub const CARD: &str = "A picture card";

const LONGEST: usize = 44;
const SHORTEST: usize = 14;
const LONGEST_LINE: usize = 160;
const LONGEST_POINTING: usize = 48;
const SHORT_START: usize = 12;

const GREETINGS: [&str; 10] = ["hey", "hi", "hello", "hiya", "um", "uh", "erm", "hola", "buenas", "oye"];
const FILLERS: [&str; 14] = [
    "so", "ok", "okay", "well", "right", "alright", "now", "please", "there", "bueno", "pues", "vale", "eh", "ahora",
];
const POINTING: [&str; 14] = [
    "this",
    "that",
    "these",
    "those",
    "it",
    "here",
    "esto",
    "esta",
    "este",
    "eso",
    "esa",
    "ese",
    "aquí",
    "explícalo",
];
const SHORTENED: [&str; 12] = [
    "mr", "mrs", "ms", "dr", "st", "sr", "sra", "jr", "vs", "etc", "no", "vol",
];
const TITLE_KEYS: [&str; 5] = ["title", "name", "heading", "label", "caption"];

fn stop(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…' | '。' | '！' | '？')
}

fn wide_stop(c: char) -> bool {
    matches!(c, '。' | '！' | '？')
}

fn closing(c: char) -> bool {
    matches!(c, '"' | '”' | '’' | '»' | ')')
}

fn loose(c: char) -> bool {
    c.is_whitespace() || stop(c) || matches!(c, ',' | ';' | ':' | '-' | '–' | '—' | '¡')
}

fn said(c: char) -> bool {
    c.is_alphanumeric()
}

fn plain(text: &str) -> String {
    let marked: String = text.chars().filter(|c| !matches!(c, '*' | '`' | '#')).collect();
    marked.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn data(text: &str) -> bool {
    let text = text.trim_start();
    let mut inside = text.chars().skip(1).skip_while(|c| c.is_whitespace());
    match text.chars().next() {
        Some('{') => matches!(inside.next(), Some('"' | '}')),
        Some('[') => matches!(inside.next(), Some('"' | '{')),
        _ => false,
    }
}

fn past_openers(line: &str) -> &str {
    let mut rest = line.trim_start_matches(loose);
    let mut opened = false;
    loop {
        let end = rest
            .find(|c: char| !c.is_alphabetic() && c != '\'' && c != '’')
            .unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        let word = word.to_lowercase();
        let next = after.chars().next();
        let ends = next.is_none_or(|c| loose(c) && !c.is_whitespace());
        let greeting = GREETINGS.contains(&word.as_str()) && next.is_none_or(loose);
        let filler = FILLERS.contains(&word.as_str()) && (ends || opened && word != "there" && word != "right");
        if !greeting && !filler {
            return rest;
        }
        opened = true;
        rest = after.trim_start_matches(loose);
    }
}

fn stops_a_sentence(before: &str, mark: char, after: &str) -> bool {
    if wide_stop(mark) {
        return true;
    }
    if after.chars().next().is_some_and(|c| !c.is_whitespace()) {
        return false;
    }
    if mark != '.' {
        return true;
    }
    let word = before.rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
    let initial = word.chars().count() == 1 && word.chars().all(char::is_uppercase);
    after.is_empty() || !initial && !SHORTENED.contains(&word.to_lowercase().as_str())
}

fn sentence(line: &str) -> (&str, &str) {
    for (at, mark) in line.char_indices().filter(|(_, c)| stop(*c)) {
        let (before, from) = line.split_at(at);
        let after = from.trim_start_matches(|c| stop(c) || closing(c));
        if stops_a_sentence(before, mark, after) {
            return line.split_at(line.len() - after.len());
        }
    }
    (line, "")
}

fn first_sentence(line: &str) -> &str {
    let (first, rest) = sentence(line);
    let rest = rest.trim();
    let brief = !first.contains(' ') && !first.ends_with(wide_stop);
    if brief && rest.chars().any(said) && utf16::utf16_len(first) < SHORT_START {
        return sentence(rest).0;
    }
    first
}

fn unstopped(text: &str) -> &str {
    text.trim_end_matches(|c: char| {
        c.is_whitespace() || matches!(c, '.' | '…' | ',' | ';' | ':' | '-' | '–' | '—' | '。')
    })
}

fn shortened(text: &str, most: usize) -> String {
    let text = unstopped(text);
    if utf16::utf16_len(text) <= most {
        return text.to_owned();
    }
    let clause = text
        .char_indices()
        .filter(|(at, c)| {
            matches!(c, ',' | ';' | ':' | '—' | '–')
                && text
                    .get(at + c.len_utf8()..)
                    .is_some_and(|after| after.starts_with(' '))
        })
        .filter_map(|(at, _)| text.get(..at))
        .map(str::trim_end)
        .rfind(|part| (SHORTEST..=most).contains(&utf16::utf16_len(part)));
    if let Some(clause) = clause {
        return clause.to_owned();
    }
    let cut = utf16::take(text, most.saturating_sub(1));
    let words = cut
        .rfind(' ')
        .and_then(|at| cut.get(..at))
        .filter(|words| utf16::utf16_len(words) >= SHORTEST);
    format!("{}…", unstopped(words.unwrap_or(&cut)))
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match (chars.next(), chars.clone().next()) {
        (Some(first), second) if first.is_lowercase() && !second.is_some_and(char::is_uppercase) => {
            first.to_uppercase().chain(chars).collect()
        }
        _ => text.to_owned(),
    }
}

fn as_data(text: &str) -> Option<&str> {
    let unfenced = text
        .trim_start()
        .strip_prefix("```")
        .and_then(|fenced| fenced.split_once('\n'));
    std::iter::once(text)
        .chain(unfenced.map(|(_, body)| body))
        .find(|body| data(body))
}

pub fn from_question(question: &str) -> Option<String> {
    if as_data(question).is_some() {
        return None;
    }
    let line = plain(question);
    let asked = first_sentence(past_openers(&line)).trim();
    asked.chars().any(said).then(|| capital(&shortened(asked, LONGEST)))
}

pub fn from_passage(question: &str, quote: &str) -> Option<String> {
    let points = utf16::utf16_len(question) <= LONGEST_POINTING
        && question
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| POINTING.contains(&word));
    let quote = plain(quote);
    let quote = quote.trim_matches(|c| matches!(c, '"' | '“' | '”' | '\'' | '‘' | '’' | '«' | '»' | ' '));
    (points && quote.chars().any(said)).then(|| format!("“{}”", shortened(quote, LONGEST - 4)))
}

pub fn numbered(name: &str, count: usize) -> String {
    if count < 2 {
        name.to_owned()
    } else {
        format!("{name} ({count})")
    }
}

fn closed(text: &str) -> Option<usize> {
    let mut escaped = false;
    text.char_indices().find_map(|(at, c)| {
        let ends = c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        ends.then_some(at)
    })
}

fn value_of(text: &str, key: &str) -> Option<String> {
    let quoted = format!("\"{key}\"");
    text.match_indices(&quoted).find_map(|(at, found)| {
        let after = text.get(at + found.len()..)?.trim_start().strip_prefix(':')?;
        let after = after.trim_start().strip_prefix('"')?;
        let raw = after.get(..closed(after).unwrap_or(after.len()))?;
        let value = serde_json::from_str::<String>(&format!("\"{raw}\"")).unwrap_or_else(|_| raw.to_owned());
        let value = plain(&value);
        value.chars().any(said).then(|| shortened(&value, LONGEST_LINE))
    })
}

pub fn about_data(text: &str) -> String {
    TITLE_KEYS
        .iter()
        .find_map(|key| value_of(text, key))
        .unwrap_or_else(|| CARD.to_owned())
}

fn without_sources(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let (before, from) = rest.split_at(open);
        let cited = from.find(']').and_then(|end| from.get(1..end)).filter(|number| {
            (1..=3).contains(&number.len())
                && number
                    .trim_start_matches(['c', 'k'])
                    .bytes()
                    .all(|b| b.is_ascii_digit())
        });
        if let Some(number) = cited {
            out.push_str(before.trim_end());
            rest = from.get(number.len() + 2..).unwrap_or_default();
        } else {
            out.push_str(before);
            out.push('[');
            rest = from.get(1..).unwrap_or_default();
        }
    }
    out.push_str(rest);
    out
}

fn cells(row: &str) -> String {
    let filled = row.split('|').map(str::trim).filter(|cell| cell.chars().any(said));
    filled.collect::<Vec<_>>().join(", ")
}

pub fn preview(text: &str) -> Option<String> {
    if let Some(found) = as_data(text) {
        return Some(about_data(found));
    }
    let (mut fenced, mut table) = (false, None);
    for line in utf16::lines(text) {
        let line = line.trim();
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || !line.chars().any(said) {
            continue;
        }
        let line = without_sources(line);
        if line.starts_with('|') {
            table.get_or_insert_with(|| cells(&line));
            continue;
        }
        let line = line.trim_start_matches(['#', '>', ' ']);
        return Some(utf16::take(line, LONGEST_LINE).into_owned());
    }
    table.map(|row| utf16::take(&row, LONGEST_LINE).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_first_thing_asked() {
        for (question, name) in [
            ("Who’s who so far? Just the people I’ve met.", "Who’s who so far?"),
            ("Catch me up on the story so far.", "Catch me up on the story so far"),
            (
                "Quiz me on what I’ve read, one question at a time.",
                "Quiz me on what I’ve read",
            ),
            ("why does Mara keep the lantern", "Why does Mara keep the lantern"),
            (
                "What did Dr. Vane say to J. Corvane? I forgot.",
                "What did Dr. Vane say to J. Corvane?",
            ),
            ("**Compare** the `two` roads", "Compare the two roads"),
            ("Wait. What happened at the bridge?", "What happened at the bridge?"),
            ("Mara?", "Mara?"),
            ("iPhone or lamp?", "iPhone or lamp?"),
            (
                "¿Quién es quién hasta ahora? Solo las personas.",
                "¿Quién es quién hasta ahora?",
            ),
            ("ランタンは誰のもの？教えて。", "ランタンは誰のもの？"),
            ("Is the bell 3.5 miles away? Really?", "Is the bell 3.5 miles away?"),
        ] {
            assert_eq!(from_question(question).as_deref(), Some(name), "{question}");
        }
    }

    #[test]
    fn spoken_openings_are_left_out_of_a_name() {
        for (question, name) in [
            (
                "Hey! Just checking you're there. Hello?",
                Some("Just checking you're there"),
            ),
            ("Hi, um, so who rang the bell?", Some("Who rang the bell?")),
            ("¡Hola! Pues, ¿quién llamó?", Some("¿quién llamó?")),
            ("Okay, tell me about the river", Some("Tell me about the river")),
            ("Well of stars, what is it?", Some("Well of stars, what is it?")),
            (
                "So long as the lamp burns, who watches?",
                Some("So long as the lamp burns, who watches?"),
            ),
            ("There is a bell. Whose?", Some("There is a bell")),
            ("Hello", None),
            ("Hello there!", None),
            ("Okay.", None),
            ("  ?! ", None),
            ("", None),
        ] {
            assert_eq!(from_question(question).as_deref(), name, "{question}");
        }
    }

    #[test]
    fn a_long_question_is_cut_between_words() {
        assert_eq!(
            from_question("Explain how the lantern keepers divided the northern road among them").as_deref(),
            Some("Explain how the lantern keepers divided…")
        );
        assert_eq!(
            from_question("Tell me about the river crossing, because I think I missed something there").as_deref(),
            Some("Tell me about the river crossing")
        );
        let unbroken = from_question(&"灯".repeat(90)).unwrap_or_default();
        assert_eq!(utf16::utf16_len(&unbroken), LONGEST);
        assert!(unbroken.ends_with('…'));
    }

    #[test]
    fn a_question_that_points_at_a_passage_is_named_by_the_passage() {
        let quote = "“The lantern swung twice, and then the whole river went dark.”";
        for asked in [
            "Explain this passage",
            "Explain this in plain words.",
            "What does it mean?",
            "Explícalo con palabras sencillas.",
        ] {
            assert_eq!(
                from_passage(asked, quote).as_deref(),
                Some("“The lantern swung twice”"),
                "{asked}"
            );
        }
        assert_eq!(from_passage("Why does Mara hesitate?", quote), None);
        assert_eq!(from_passage("Explain this passage", " … "), None);
        assert_eq!(from_passage("What’s this?", "Run.").as_deref(), Some("“Run”"));
    }

    #[test]
    fn a_repeated_name_carries_its_number() {
        assert_eq!(numbered("Who’s who so far?", 1), "Who’s who so far?");
        assert_eq!(numbered("Who’s who so far?", 3), "Who’s who so far? (3)");
    }

    #[test]
    fn a_preview_is_the_first_line_a_person_would_read() {
        for (text, line) in [
            (
                "The bell rang.[1] Then [c2] silence.",
                Some("The bell rang. Then silence."),
            ),
            ("\n---\n## The keepers\nMore", Some("The keepers")),
            ("| Who | Role |\n| --- | --- |\n| Mara | Keeper |", Some("Who, Role")),
            (
                "| Who | Role |\n| --- | --- |\n\nThat’s everyone.",
                Some("That’s everyone."),
            ),
            ("```chart\nMara: 3\n```\nMara leads.", Some("Mara leads.")),
            ("[Mara](x) keeps [the] lamp", Some("[Mara](x) keeps [the] lamp")),
            ("```chart\nMara: 3\n```", None),
            ("  \n", None),
        ] {
            assert_eq!(preview(text).as_deref(), line, "{text}");
        }
    }

    #[test]
    fn data_is_named_by_what_it_is_about() {
        for (text, line) in [
            (r#"{"cook":{"title":"Scrambled Eggs","serves":3}}"#, "Scrambled Eggs"),
            (r#"{"cook":{"title":"Scrambled Eggs","ingred"#, "Scrambled Eggs"),
            (r#"{ "steps": [], "name" : "A \"quiet\" lamp" }"#, "A \"quiet\" lamp"),
            ("```json\n{\n  \"title\": \"The road\"\n}\n```", "The road"),
            (r#"[{"label":"North"}]"#, "North"),
            (r#"{"serves":3}"#, CARD),
            (r#"{"title":"The unfinished la"#, "The unfinished la"),
        ] {
            assert_eq!(preview(text).as_deref(), Some(line), "{text}");
            assert_eq!(from_question(text), None);
        }
    }
}
