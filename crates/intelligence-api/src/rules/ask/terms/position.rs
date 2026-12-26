use crate::rules::pattern::{Case, P, Regex, alt, lit, opt, spaces};
use crate::rules::text::{lower, remove_suffix, string, u};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub chapters: Vec<i32>,
    pub ahead: Option<i32>,
}

impl Position {
    pub fn label(&self, numbered: bool) -> String {
        if numbered {
            chapters_label(&self.chapters)
        } else {
            String::new()
        }
    }
}

pub(crate) fn chapters_label(chapters: &[i32]) -> String {
    match chapters {
        [] => String::new(),
        [one] => format!("Chapter {one}"),
        [first, .., last] => format!("Chapters {first}–{last}"),
    }
}

const NUMBERS: &[(&str, i32)] = &[
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
    ("twenty", 20),
    ("few", 3),
    ("couple", 2),
    ("couple of", 2),
];

fn digits(min: usize, max: usize) -> P {
    P::Rep(Box::new(P::One(crate::rules::pattern::digit)), min, max)
}

fn seq(parts: Vec<P>) -> P {
    P::Seq(parts)
}

fn number(n: usize) -> P {
    P::Cap(
        n,
        Box::new(P::Alt(
            std::iter::once(digits(1, 4))
                .chain(NUMBERS.iter().take(20).map(|(w, _)| lit(w)))
                .collect(),
        )),
    )
}

struct Patterns {
    chapter_number: Regex,
    last_few: Regex,
    previous: Regex,
    latest: Regex,
    this: Regex,
    so_far: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: std::sync::OnceLock<Patterns> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        let b = || P::Bound;
        let s = || spaces(1);
        let w = lit;
        let exact = |p: P, groups| Regex::new(p, groups, Case::Exact);
        let range = opt(seq(vec![
            spaces(0),
            alt(&["-", "–", "—", "to", "through", "and", "&"]),
            spaces(0),
            number(2),
        ]));
        let few = P::Cap(
            1,
            Box::new(P::Alt(vec![
                digits(1, 3),
                alt(&[
                    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "few",
                ]),
                seq(vec![w("couple"), opt(w(" of"))]),
            ])),
        );
        Patterns {
            chapter_number: exact(
                seq(vec![
                    b(),
                    P::Alt(vec![
                        seq(vec![w("chapter"), opt(w("s"))]),
                        seq(vec![w("ch"), opt(w("."))]),
                    ]),
                    s(),
                    number(1),
                    range,
                    b(),
                ]),
                2,
            ),
            last_few: exact(
                seq(vec![
                    b(),
                    alt(&["last", "past", "previous", "latest", "recent"]),
                    s(),
                    few,
                    s(),
                    w("chapters"),
                    b(),
                ]),
                1,
            ),
            previous: exact(
                P::Alt(vec![
                    seq(vec![
                        b(),
                        alt(&["previous", "prior", "preceding"]),
                        s(),
                        w("chapter"),
                        b(),
                    ]),
                    seq(vec![b(), w("chapter"), s(), w("before"), b()]),
                ]),
                0,
            ),
            latest: exact(latest(), 0),
            this: exact(this(), 0),
            so_far: exact(so_far(), 0),
        }
    })
}

fn latest() -> P {
    let b = || P::Bound;
    let s = || spaces(1);
    let w = lit;
    let i_we = || alt(&["i", "we"]);
    let read = || alt(&["read", "finished"]);
    P::Alt(vec![
        seq(vec![
            b(),
            P::Alt(vec![
                w("last"),
                w("latest"),
                seq(vec![w("most"), s(), w("recent")]),
                w("recent"),
            ]),
            s(),
            w("chapter"),
            b(),
        ]),
        seq(vec![
            b(),
            w("chapter"),
            s(),
            i_we(),
            s(),
            opt(seq(vec![w("just"), s()])),
            read(),
            b(),
        ]),
        seq(vec![b(), i_we(), s(), w("just"), s(), read(), b()]),
    ])
}

fn this() -> P {
    let b = || P::Bound;
    let s = || spaces(1);
    let w = lit;
    P::Alt(vec![
        seq(vec![b(), alt(&["this", "current", "present"]), s(), w("chapter"), b()]),
        seq(vec![
            b(),
            w("chapter"),
            s(),
            P::Alt(vec![
                seq(vec![w("i"), opt(w("'")), w("m")]),
                seq(vec![w("i"), s(), w("am")]),
                seq(vec![w("we"), opt(w("'")), w("re")]),
            ]),
            s(),
            alt(&["on", "in", "reading"]),
            b(),
        ]),
    ])
}

fn so_far() -> P {
    let b = || P::Bound;
    let s = || spaces(1);
    let w = lit;
    P::Alt(vec![
        seq(vec![b(), w("so"), s(), w("far"), b()]),
        seq(vec![
            b(),
            w("up"),
            s(),
            w("to"),
            s(),
            P::Alt(vec![w("now"), w("here"), seq(vec![w("this"), s(), w("point")])]),
            b(),
        ]),
        seq(vec![b(), w("until"), s(), w("now"), b()]),
        seq(vec![
            b(),
            w("everything"),
            s(),
            P::Alt(vec![
                seq(vec![w("i"), opt(w("'")), w("ve")]),
                seq(vec![w("i"), s(), w("have")]),
            ]),
            s(),
            w("read"),
            b(),
        ]),
        seq(vec![
            b(),
            w("from"),
            s(),
            w("the"),
            s(),
            alt(&["start", "beginning"]),
            b(),
        ]),
    ])
}

fn number_of(word: &[u16]) -> Option<i32> {
    if !word.is_empty() && word.iter().all(|&c| (0x30..=0x39).contains(&c)) {
        return string(word).parse().ok();
    }
    NUMBERS
        .iter()
        .find(|(w, _)| w.encode_utf16().eq(word.iter().copied()))
        .map(|&(_, n)| n)
}

fn plain(question: &str) -> Vec<u16> {
    let straight = |c| if c == 0x2019 { u16::from(b'\'') } else { c };
    lower(&u(question)).into_iter().map(straight).collect()
}

pub(crate) fn chapter_asked(question: &str) -> Option<i32> {
    let q = plain(question);
    let found = patterns().chapter_number.find(&q, 0)?;
    number_of(found.group(&q, 1)).filter(|&number| number > 0)
}

pub fn ask_position(question: &str, up_to: i32) -> Option<Position> {
    if up_to < 1 {
        return None;
    }
    let q = plain(question);
    let span = |from: i32, to: i32| Position {
        chapters: (from.max(1)..=to.min(up_to)).collect(),
        ahead: None,
    };
    let p = patterns();
    if let Some(m) = p.chapter_number.find(&q, 0)
        && let Some(a) = number_of(m.group(&q, 1))
        && let second = m.group(&q, 2)
        && let Some(b) = if second.is_empty() { Some(a) } else { number_of(second) }
        && a.min(b) >= 1
    {
        let (from, to) = (a.min(b), a.max(b));
        if from > up_to {
            return Some(Position {
                chapters: Vec::new(),
                ahead: Some(from),
            });
        }
        return Some(span(from, to));
    }
    if let Some(m) = p.last_few.find(&q, 0)
        && let Some(n) = number_of(remove_suffix(m.group(&q, 1), " of")).filter(|&n| n >= 1)
    {
        return Some(span(up_to - n + 1, up_to));
    }
    if p.previous.contains(&q) {
        let at = (up_to - 1).max(1);
        return Some(span(at, at));
    }
    if p.latest.contains(&q) {
        return Some(span(up_to - 1, up_to));
    }
    if p.this.contains(&q) {
        return Some(span(up_to, up_to));
    }
    if p.so_far.contains(&q) {
        return Some(span(1, up_to));
    }
    None
}
