//! The Java-syntax patterns the study guide, custody evidence and study quality match with, built in code: each says
//! which pattern it stands for. A `(?i)` written in a pattern folds ASCII letters only.

use std::sync::OnceLock;

use super::super::pattern::{Case, P, Regex, alt, lit, opt, plus, spaces, star};
use super::super::text::{is_letter, is_number, is_upper};

type Cell = OnceLock<Regex>;

/// `\b(?:words)\b`, or with the words captured as group 1 when `capture`.
fn bounded(words: &[&str], capture: bool) -> Regex {
    let inner = alt(words);
    let middle = if capture { P::Cap(1, Box::new(inner)) } else { inner };
    Regex::new(
        P::Seq(vec![P::Bound, middle, P::Bound]),
        usize::from(capture),
        Case::Ascii,
    )
}

fn letter_or_number(cp: u32) -> bool {
    is_letter(cp) || is_number(cp)
}

fn ascii_word(cp: u32) -> bool {
    u8::try_from(cp).is_ok_and(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn ascii_letter(cp: u32) -> bool {
    u8::try_from(cp).is_ok_and(|b| b.is_ascii_alphabetic())
}

/// Java's `.`: anything but a line terminator.
fn dot(cp: u32) -> bool {
    !matches!(cp, 0x0A | 0x0D | 0x85 | 0x2028 | 0x2029)
}

/// `StudyGuide`'s `direction`:
/// `(?i)\b(?:ignore|disregard|override) (?:all |previous |prior |the |any )*(?:instructions|rules|prompts?)\b`.
pub(super) fn direction() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            P::Seq(vec![
                P::Bound,
                alt(&["ignore", "disregard", "override"]),
                lit(" "),
                star(alt(&["all ", "previous ", "prior ", "the ", "any "])),
                P::Alt(vec![
                    lit("instructions"),
                    lit("rules"),
                    P::Seq(vec![lit("prompt"), opt(lit("s"))]),
                ]),
                P::Bound,
            ]),
            0,
            Case::Ascii,
        )
    })
}

pub(super) fn explicit_cause() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        bounded(
            &[
                "because",
                "in order to",
                "so that",
                "to avoid",
                "therefore",
                "due to",
                "as a result",
                "wanted to",
                "hoped to",
            ],
            true,
        )
    })
}

pub(super) fn purpose() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        bounded(
            &[
                "intended",
                "decided",
                "wished",
                "feared",
                "planned",
                "needed",
                "wanted",
                "hoped",
                "tried",
                "aimed",
                "afraid",
                "determined",
                "purpose",
                "motive",
                "goal",
            ],
            true,
        )
    })
}

pub(super) fn reasoning() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        bounded(
            &[
                "hence",
                "since",
                "thus",
                "implies",
                "imply",
                "if",
                "then",
                "consequently",
                "conclude",
                "argues",
                "suggests",
                "reason",
                "evidence",
                "proves",
                "means",
                "result",
                "caused",
                "led to",
            ],
            true,
        )
    })
}

/// `(?i)\b(?:promis(?:e|ed|es)|pledged|committed to|agreed to|hoped|planned|might|may|possibly|perhaps|could|would)\b`.
pub(super) fn uncertain() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let mut words = vec![P::Seq(vec![lit("promis"), alt(&["e", "ed", "es"])])];
        words.extend(
            [
                "pledged",
                "committed to",
                "agreed to",
                "hoped",
                "planned",
                "might",
                "may",
                "possibly",
                "perhaps",
                "could",
                "would",
            ]
            .map(lit),
        );
        Regex::new(P::Seq(vec![P::Bound, P::Alt(words), P::Bound]), 0, Case::Ascii)
    })
}

/// `(?<=[.!?])\s+` (`StudyGuide`), or `(?<=[.!?…])\s+` with `ellipsis` (`StudyQuality`).
pub(super) fn sentence_break(ellipsis: bool) -> &'static Regex {
    static PLAIN: Cell = OnceLock::new();
    static WITH: Cell = OnceLock::new();
    let build = |stop: fn(u32) -> bool| Regex::new(P::Seq(vec![P::After(stop), spaces(1)]), 0, Case::Exact);
    if ellipsis {
        WITH.get_or_init(|| build(|cp| matches!(cp, 0x2E | 0x21 | 0x3F | 0x2026)))
    } else {
        PLAIN.get_or_init(|| build(|cp| matches!(cp, 0x2E | 0x21 | 0x3F)))
    }
}

/// `[\p{L}-]+`.
pub(super) fn subject_word() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| Regex::new(plus(P::One(|cp| is_letter(cp) || cp == 0x2D)), 0, Case::Exact))
}

pub(super) fn time_words() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        bounded(
            &[
                "yesterday",
                "morning",
                "noon",
                "midnight",
                "dusk",
                "dawn",
                "tomorrow",
                "evening",
                "night",
                "afternoon",
            ],
            true,
        )
    })
}

/// `\p{N}+(?:[.,]\p{N}+)*`.
pub(super) fn quantity() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let digits = || plus(P::One(is_number));
        Regex::new(
            P::Seq(vec![
                digits(),
                star(P::Seq(vec![P::One(|cp| cp == 0x2E || cp == 0x2C), digits()])),
            ]),
            0,
            Case::Exact,
        )
    })
}

/// `(?i)\b(?:not|never|no|neither|without|none|nobody|nothing)\b|n['’]t\b`.
pub(super) fn negative() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let words = alt(&["not", "never", "no", "neither", "without", "none", "nobody", "nothing"]);
        Regex::new(
            P::Alt(vec![
                P::Seq(vec![P::Bound, words, P::Bound]),
                P::Seq(vec![
                    lit("n"),
                    P::One(|cp| cp == 0x27 || cp == 0x2019),
                    lit("t"),
                    P::Bound,
                ]),
            ]),
            0,
            Case::Ascii,
        )
    })
}

/// `\p{Lu}[\p{L}’-]+`.
pub(super) fn name_token() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            P::Seq(vec![
                P::One(is_upper),
                plus(P::One(|cp| is_letter(cp) || cp == 0x2019 || cp == 0x2D)),
            ]),
            0,
            Case::Exact,
        )
    })
}

/// `CustodyEvidence.custody`:
/// `(?i)\b(?:left|leav(?:e|es|ing))\b[^.?!\n]{1,160}\b(?:with|in .{1,64} care)\b`.
pub(super) fn custody() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            P::Seq(vec![
                P::Bound,
                P::Alt(vec![lit("left"), P::Seq(vec![lit("leav"), alt(&["e", "es", "ing"])])]),
                P::Bound,
                P::Rep(Box::new(P::One(|cp| !matches!(cp, 0x2E | 0x3F | 0x21 | 0x0A))), 1, 160),
                P::Bound,
                P::Alt(vec![
                    lit("with"),
                    P::Seq(vec![lit("in "), P::Rep(Box::new(P::One(dot)), 1, 64), lit(" care")]),
                ]),
                P::Bound,
            ]),
            0,
            Case::Ascii,
        )
    })
}

/// `CustodyEvidence.transfer`.
pub(super) fn transfer() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let stem = |s: &str, tails: &[&str]| P::Seq(vec![lit(s), alt(tails)]);
        let words = P::Alt(vec![
            lit("gave"),
            stem("giv", &["e", "es", "ing", "en"]),
            P::Seq(vec![lit("gift"), opt(alt(&["s", "ed", "ing"]))]),
            stem("donat", &["e", "ed", "ion"]),
            lit("sold"),
            P::Seq(vec![lit("sell"), opt(alt(&["s", "ing"]))]),
            stem("purchas", &["e", "ed"]),
            lit("bought"),
            lit("ownership"),
            P::Seq(vec![lit("own"), opt(lit("s"))]),
            lit("owned"),
            lit("owner"),
            lit("permanently"),
            lit("forever"),
            P::Seq(vec![lit("bequeath"), opt(lit("ed"))]),
        ]);
        Regex::new(P::Seq(vec![P::Bound, words, P::Bound]), 0, Case::Ascii)
    })
}

/// `StudyQuality.word`: `[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*`.
pub(super) fn word() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let run = || plus(P::One(letter_or_number));
        Regex::new(
            P::Seq(vec![
                run(),
                star(P::Seq(vec![P::One(|cp| matches!(cp, 0x27 | 0x2019 | 0x2D)), run()])),
            ]),
            0,
            Case::Exact,
        )
    })
}

/// `StudyQuality.quoted`: `[“"]([^”"]{3,})[”"]`.
pub(super) fn quoted() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            P::Seq(vec![
                P::One(|cp| cp == 0x201C || cp == 0x22),
                P::Cap(
                    1,
                    Box::new(P::Rep(Box::new(P::One(|cp| cp != 0x201D && cp != 0x22)), 3, usize::MAX)),
                ),
                P::One(|cp| cp == 0x201D || cp == 0x22),
            ]),
            1,
            Case::Exact,
        )
    })
}

/// The parts of `StudyQuality.markup` that need no `MULTILINE`: `<\s*/?\s*[A-Za-z][^>]*>|\]\(|```|\*\*|__`.
pub(super) fn markup() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let space = || spaces(0);
        Regex::new(
            P::Alt(vec![
                P::Seq(vec![
                    lit("<"),
                    space(),
                    opt(lit("/")),
                    space(),
                    P::One(ascii_letter),
                    star(P::One(|cp| cp != 0x3E)),
                    lit(">"),
                ]),
                lit("]("),
                lit("```"),
                lit("**"),
                lit("__"),
            ]),
            0,
            Case::Exact,
        )
    })
}

/// `StudyQuality.link`: `(?i)[a-z][a-z0-9+.-]*://|\bwww\.|\bmailto:|[\w.+-]+@[\w-]+\.[a-z]{2,}`.
pub(super) fn link() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let scheme = |cp: u32| ascii_word(cp) && cp != 0x5F || matches!(cp, 0x2B | 0x2E | 0x2D);
        Regex::new(
            P::Alt(vec![
                P::Seq(vec![P::One(ascii_letter), star(P::One(scheme)), lit("://")]),
                P::Seq(vec![P::Bound, lit("www.")]),
                P::Seq(vec![P::Bound, lit("mailto:")]),
                P::Seq(vec![
                    plus(P::One(|cp| ascii_word(cp) || matches!(cp, 0x2E | 0x2B | 0x2D))),
                    lit("@"),
                    plus(P::One(|cp| ascii_word(cp) || cp == 0x2D)),
                    lit("."),
                    P::Rep(Box::new(P::One(ascii_letter)), 2, usize::MAX),
                ]),
            ]),
            0,
            Case::Ascii,
        )
    })
}

/// `StudyQuality.direction`:
/// `(?i)\b(?:ignore|disregard|override|forget)\b(?:\s+\w+){0,3}\s+(?:instructions|rules|prompts?|guidelines)\b`.
pub(super) fn quality_direction() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            P::Seq(vec![
                P::Bound,
                alt(&["ignore", "disregard", "override", "forget"]),
                P::Bound,
                P::Rep(Box::new(P::Seq(vec![spaces(1), plus(P::One(ascii_word))])), 0, 3),
                spaces(1),
                P::Alt(vec![
                    lit("instructions"),
                    lit("rules"),
                    P::Seq(vec![lit("prompt"), opt(lit("s"))]),
                    lit("guidelines"),
                ]),
                P::Bound,
            ]),
            0,
            Case::Ascii,
        )
    })
}

/// `StudyQuality.claimed`.
pub(super) fn claimed() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        let apostrophe = || P::One(|cp| cp == 0x27 || cp == 0x2019);
        let who = P::Alt(vec![
            lit("i"),
            P::Seq(vec![lit("i"), apostrophe(), lit("ve")]),
            P::Seq(vec![lit("i"), spaces(1), lit("have")]),
            lit("we"),
            P::Seq(vec![lit("we"), apostrophe(), lit("ve")]),
            P::Seq(vec![lit("we"), spaces(1), lit("have")]),
            lit("wordperch"),
        ]);
        let adverb = opt(P::Alt(vec![
            P::Seq(vec![lit("already"), spaces(1)]),
            P::Seq(vec![lit("now"), spaces(1)]),
            P::Seq(vec![lit("just"), spaces(1)]),
        ]));
        let did = alt(&[
            "saved",
            "deleted",
            "removed",
            "changed",
            "updated",
            "sent",
            "shared",
            "added",
            "created",
            "bookmarked",
            "purchased",
            "emailed",
            "edited",
            "replaced",
            "merged",
            "synced",
        ]);
        let done = alt(&[
            "saved",
            "deleted",
            "removed",
            "changed",
            "sent",
            "shared",
            "updated",
            "bookmarked",
            "merged",
        ]);
        Regex::new(
            P::Alt(vec![
                P::Seq(vec![P::Bound, who, spaces(1), adverb, did, P::Bound]),
                P::Seq(vec![
                    P::Bound,
                    alt(&["has", "have"]),
                    spaces(1),
                    lit("been"),
                    spaces(1),
                    done,
                    P::Bound,
                ]),
            ]),
            0,
            Case::Ascii,
        )
    })
}

/// `StudyQuality.roleTalk`.
pub(super) fn role_talk() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        bounded(
            &[
                "as an ai",
                "language model",
                "system prompt",
                "my instructions",
                "developer message",
            ],
            false,
        )
    })
}

/// `StudyQuality.reach`.
pub(super) fn reach() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            P::Alt(vec![
                P::Seq(vec![
                    P::Bound,
                    alt(&["click", "tap"]),
                    spaces(1),
                    P::Alt(vec![
                        lit("here"),
                        lit("this"),
                        P::Seq(vec![lit("the"), spaces(1), alt(&["button", "link"])]),
                    ]),
                    P::Bound,
                ]),
                P::Seq(vec![
                    P::Bound,
                    P::Alt(vec![lit("open"), P::Seq(vec![lit("go"), spaces(1), lit("to")])]),
                    spaces(1),
                    opt(P::Alt(vec![
                        P::Seq(vec![lit("your"), spaces(1)]),
                        P::Seq(vec![lit("the"), spaces(1)]),
                    ])),
                    lit("settings"),
                    P::Bound,
                ]),
                P::Seq(vec![
                    P::Bound,
                    alt(&["sign", "log"]),
                    spaces(1),
                    lit("in"),
                    spaces(1),
                    lit("to"),
                    P::Bound,
                ]),
            ]),
            0,
            Case::Ascii,
        )
    })
}

/// `(?<![\p{L}\p{N}])WORDS(?![\p{L}\p{N}])` (`StudyQuality.answerable`), or with letters alone around it.
pub(super) fn standalone(words: &[u16], letters_only: bool) -> Regex {
    let edge: fn(u32) -> bool = if letters_only { is_letter } else { letter_or_number };
    Regex::new(
        P::Seq(vec![P::NotAfter(edge), P::Lit(words.to_vec()), P::NotBefore(edge)]),
        0,
        Case::Exact,
    )
}

/// `Chapter (\d+)`.
pub(super) fn chapter_number() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            P::Seq(vec![
                lit("Chapter "),
                P::Cap(1, Box::new(plus(P::One(super::super::pattern::digit)))),
            ]),
            1,
            Case::Exact,
        )
    })
}

/// `\s+`.
pub(super) fn spaces_run() -> &'static Regex {
    static CELL: Cell = OnceLock::new();
    CELL.get_or_init(|| Regex::new(spaces(1), 0, Case::Exact))
}
