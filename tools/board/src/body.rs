use std::fmt::Arguments;

pub(crate) fn add(out: &mut String, text: Arguments<'_>) {
    out.push_str(&text.to_string());
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Criterion {
    line: usize,
    pub(crate) done: bool,
    pub(crate) text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Section {
    pub(crate) title: String,
    pub(crate) text: String,
}

const OPEN: [&str; 2] = ["- [ ] ", "* [ ] "];
const DONE: [&str; 4] = ["- [x] ", "* [x] ", "- [X] ", "* [X] "];

fn boxed(line: &str) -> Option<(bool, &str)> {
    let line = line.trim_start();
    let open = OPEN.iter().find_map(|mark| line.strip_prefix(mark));
    let done = || DONE.iter().find_map(|mark| line.strip_prefix(mark));
    open.map(|text| (false, text))
        .or_else(|| done().map(|text| (true, text)))
}

fn outside_code(body: &str) -> impl Iterator<Item = (usize, &str, bool)> {
    let mut code = false;
    body.lines().enumerate().map(move |(index, line)| {
        let fence = line.trim_start().starts_with("```");
        if fence {
            code = !code;
        }
        (index, line, code || fence)
    })
}

pub(crate) fn criteria(body: &str) -> Vec<Criterion> {
    let mut found: Vec<Criterion> = Vec::new();
    let mut inside = false;
    for (index, line, code) in outside_code(body) {
        if code {
            inside = false;
        } else if let Some((done, text)) = boxed(line) {
            found.push(Criterion {
                line: index,
                done,
                text: text.trim().to_owned(),
            });
            inside = true;
        } else if inside
            && line.starts_with("  ")
            && let Some(last) = found.last_mut()
        {
            last.text.push(' ');
            last.text.push_str(line.trim());
        } else {
            inside = false;
        }
    }
    found
}

pub(crate) fn mark(body: &str, picked: &[usize], done: bool) -> anyhow::Result<String> {
    let all = criteria(body);
    let mut lines = Vec::new();
    for number in picked {
        let criterion = number
            .checked_sub(1)
            .and_then(|index| all.get(index))
            .ok_or_else(|| anyhow::anyhow!("there is no criterion {number}: this issue has {}", all.len()))?;
        lines.push(criterion.line);
    }
    let (from, to): (&[&str], &str) = if done {
        (&["[ ]"], "[x]")
    } else {
        (&["[x]", "[X]"], "[ ]")
    };
    let mut out: Vec<String> = Vec::new();
    for (index, line) in body.lines().enumerate() {
        let mark = from.iter().find(|mark| line.contains(*mark));
        match mark {
            Some(mark) if lines.contains(&index) => out.push(line.replacen(mark, to, 1)),
            _ => out.push(line.to_owned()),
        }
    }
    let mut text = out.join("\n");
    if body.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

pub(crate) fn sections(body: &str) -> Vec<Section> {
    let mut found = vec![Section {
        title: String::new(),
        text: String::new(),
    }];
    for (_, line, code) in outside_code(body) {
        let level = line.bytes().take_while(|b| *b == b'#').count();
        let heading = line.get(level..).and_then(|rest| rest.strip_prefix(' '));
        match heading {
            Some(title) if !code && (1..=6).contains(&level) => found.push(Section {
                title: title.trim().to_owned(),
                text: String::new(),
            }),
            _ => {
                if let Some(last) = found.last_mut() {
                    last.text.push_str(line);
                    last.text.push('\n');
                }
            }
        }
    }
    found.retain(|s| !s.title.is_empty() || !s.text.trim().is_empty());
    for section in &mut found {
        section.text = section.text.trim().to_owned();
    }
    found
}

pub(crate) fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("](") {
        let Some((url, tail)) = after.split_once(')') else {
            break;
        };
        match before.rfind('[') {
            Some(start) if !url.contains(char::is_whitespace) => {
                out.push_str(before.get(..start).unwrap_or_default());
                out.push_str(before.get(start + 1..).unwrap_or_default());
            }
            _ => {
                out.push_str(before);
                out.push_str("](");
                out.push_str(url);
                out.push(')');
            }
        }
        rest = tail;
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn clip(text: &str, most: usize) -> String {
    let text = plain(text);
    if text.chars().count() <= most {
        return text;
    }
    let short: String = text.chars().take(most).collect();
    let end = short.rfind(' ').unwrap_or(short.len());
    format!("{}…", short.get(..end).unwrap_or_default().trim_end())
}

pub(crate) fn lead(body: &str, most: usize) -> String {
    sections(body)
        .iter()
        .map(|section| {
            section
                .text
                .lines()
                .take_while(|line| boxed(line).is_none())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .find(|text| !text.trim().is_empty())
        .map_or_default(|text| clip(&text, most))
}
