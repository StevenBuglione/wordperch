//! openui-lang's tokens (`Lexer.tokenize`). Characters it has no token for are skipped, as the library skips them.

/// A token's kind, named as the library names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Newline,
    LParen,
    RParen,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Equals,
    EqEq,
    NotEq,
    Not,
    Greater,
    GreaterEq,
    Less,
    LessEq,
    And,
    Or,
    Dot,
    Question,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Str,
    Num,
    True,
    False,
    Null,
    StateVar,
    Type,
    Ident,
    BuiltinCall,
    Eof,
}

/// A token and its text: the name, the string's value (`None` when a `\u` escape left half a surrogate pair, which
/// a Rust string can't hold), or the number.
#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub(crate) kind: Kind,
    pub(crate) text: Option<String>,
    pub(crate) number: f64,
}

impl Token {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            text: None,
            number: 0.0,
        }
    }

    fn text(kind: Kind, text: Option<String>) -> Self {
        Self {
            kind,
            text,
            number: 0.0,
        }
    }
}

fn is_alpha(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

pub(crate) fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The kinds after which `-` is subtraction rather than a negative number.
fn ends_value(kind: Kind) -> bool {
    use Kind::{BuiltinCall, False, Ident, Null, Num, RBrack, RParen, StateVar, Str, True, Type};
    matches!(
        kind,
        Num | Str | Ident | Type | RParen | RBrack | True | False | Null | StateVar | BuiltinCall
    )
}

pub(crate) fn tokenize(src: &str) -> Vec<Token> {
    let s: Vec<char> = src.chars().collect();
    let mut tokens = Vec::with_capacity(s.len() / 3 + 8);
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if matches!(c, ' ' | '\t' | '\r') {
            i += 1;
        } else if let Some((kind, width)) = punctuation(&s, i) {
            tokens.push(Token::new(kind));
            i += width;
        } else if c == '#' || c == '/' && s.get(i + 1) == Some(&'/') {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
        } else if c == '"' {
            i = double_quoted(&s, i, &mut tokens);
        } else if c == '\'' {
            i = single_quoted(&s, i, &mut tokens);
        } else if c == '-'
            && (tokens.last().is_some_and(|t: &Token| ends_value(t.kind))
                || !s.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            tokens.push(Token::new(Kind::Minus));
            i += 1;
        } else if c.is_ascii_digit() || c == '-' {
            let end = scan_number(&s, i);
            let literal: String = s[i..end].iter().collect();
            tokens.push(Token {
                kind: Kind::Num,
                text: None,
                number: string_to_number(&literal),
            });
            i = end;
        } else if (c == '$' || c == '@') && s.get(i + 1).copied().is_some_and(is_alpha) {
            let start = i + 1;
            i = start;
            while i < s.len() && is_word(s[i]) {
                i += 1;
            }
            let (kind, from) = if c == '$' {
                (Kind::StateVar, start - 1)
            } else {
                (Kind::BuiltinCall, start)
            };
            tokens.push(Token::text(kind, Some(s[from..i].iter().collect())));
        } else if is_alpha(c) {
            let start = i;
            while i < s.len() && is_word(s[i]) {
                i += 1;
            }
            tokens.push(word(s[start..i].iter().collect()));
        } else {
            i += 1;
        }
    }
    tokens.push(Token::new(Kind::Eof));
    tokens
}

fn word(word: String) -> Token {
    match word.as_str() {
        "true" => Token::new(Kind::True),
        "false" => Token::new(Kind::False),
        "null" => Token::new(Kind::Null),
        _ => {
            let kind = if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                Kind::Type
            } else {
                Kind::Ident
            };
            Token::text(kind, Some(word))
        }
    }
}

fn punctuation(s: &[char], i: usize) -> Option<(Kind, usize)> {
    let next_is = |c: char| s.get(i + 1) == Some(&c);
    let pair = |single: Kind, double: Kind, second: char| if next_is(second) { (double, 2) } else { (single, 1) };
    Some(match s[i] {
        '\n' => (Kind::Newline, 1),
        '(' => (Kind::LParen, 1),
        ')' => (Kind::RParen, 1),
        '[' => (Kind::LBrack, 1),
        ']' => (Kind::RBrack, 1),
        '{' => (Kind::LBrace, 1),
        '}' => (Kind::RBrace, 1),
        ',' => (Kind::Comma, 1),
        ':' => (Kind::Colon, 1),
        '=' => pair(Kind::Equals, Kind::EqEq, '='),
        '!' => pair(Kind::Not, Kind::NotEq, '='),
        '>' => pair(Kind::Greater, Kind::GreaterEq, '='),
        '<' => pair(Kind::Less, Kind::LessEq, '='),
        '&' => pair(Kind::And, Kind::And, '&'),
        '|' => pair(Kind::Or, Kind::Or, '|'),
        '.' => (Kind::Dot, 1),
        '?' => (Kind::Question, 1),
        '+' => (Kind::Plus, 1),
        '*' => (Kind::Star, 1),
        '/' if !next_is('/') => (Kind::Slash, 1),
        '%' => (Kind::Percent, 1),
        _ => return None,
    })
}

fn scan_number(s: &[char], from: usize) -> usize {
    let digit = |i: usize| s.get(i).is_some_and(char::is_ascii_digit);
    let mut i = from;
    if s[i] == '-' {
        i += 1;
    }
    while digit(i) {
        i += 1;
    }
    if s.get(i) == Some(&'.') && digit(i + 1) {
        i += 1;
        while digit(i) {
            i += 1;
        }
    }
    if matches!(s.get(i), Some('e' | 'E')) {
        i += 1;
        if matches!(s.get(i), Some('+' | '-')) {
            i += 1;
        }
        while digit(i) {
            i += 1;
        }
    }
    i
}

/// JavaScript's `Number(text)` for what [`scan_number`] reads: a decimal literal, otherwise `NaN`.
fn string_to_number(text: &str) -> f64 {
    let s = text.strip_prefix('-').unwrap_or(text);
    let mantissa = s.split(['e', 'E']).next().unwrap_or("");
    let exponent = s.find(['e', 'E']).map(|at| s[at + 1..].trim_start_matches(['+', '-']));
    if mantissa.is_empty() || exponent.is_some_and(str::is_empty) {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

/// A double-quoted string: its JSON value, or when that isn't valid JSON, the text between the quotes as written.
fn double_quoted(s: &[char], from: usize, tokens: &mut Vec<Token>) -> usize {
    let mut i = from + 1;
    let mut closed = false;
    while i < s.len() {
        match s[i] {
            '\\' => i += 2,
            '"' => {
                i += 1;
                closed = true;
                break;
            }
            _ => i += 1,
        }
    }
    let i = i.min(s.len());
    let raw = &s[from..i];
    let inner = if closed { &raw[1..raw.len() - 1] } else { &raw[1..] };
    let text = match json_string(inner) {
        Some(units) => String::from_utf16(&units).ok(),
        // The text between the quotes, as written; an unclosed string loses a last `"` too (an escaped one).
        None => Some(
            raw[1..if raw.len() > 1 && raw[raw.len() - 1] == '"' {
                raw.len() - 1
            } else {
                raw.len()
            }]
                .iter()
                .collect(),
        ),
    };
    tokens.push(Token::text(Kind::Str, text));
    i
}

/// A JSON string's value as UTF-16, or `None` when it isn't valid JSON (`Lexer.jsonString`).
fn json_string(inner: &[char]) -> Option<Vec<u16>> {
    let mut out = Vec::with_capacity(inner.len());
    let mut i = 0;
    while i < inner.len() {
        let c = inner[i];
        if c == '"' || c < ' ' {
            return None;
        }
        if c != '\\' {
            let mut buf = [0u16; 2];
            out.extend_from_slice(c.encode_utf16(&mut buf));
            i += 1;
            continue;
        }
        let unit = match inner.get(i + 1)? {
            '"' => u16::from(b'"'),
            '\\' => u16::from(b'\\'),
            '/' => u16::from(b'/'),
            'b' => 8,
            'f' => 12,
            'n' => u16::from(b'\n'),
            'r' => u16::from(b'\r'),
            't' => u16::from(b'\t'),
            'u' => {
                let hex: String = inner.get(i + 2..i + 6)?.iter().collect();
                if !hex.chars().all(|h| h.is_ascii_hexdigit()) {
                    return None;
                }
                out.push(u16::from_str_radix(&hex, 16).ok()?);
                i += 6;
                continue;
            }
            _ => return None,
        };
        out.push(unit);
        i += 2;
    }
    Some(out)
}

fn single_quoted(s: &[char], from: usize, tokens: &mut Vec<Token>) -> usize {
    let mut i = from + 1;
    let mut text = String::new();
    while i < s.len() {
        match s[i] {
            '\\' => {
                i += 1;
                if let Some(&escaped) = s.get(i) {
                    text.push(match escaped {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                    i += 1;
                }
            }
            '\'' => {
                i += 1;
                break;
            }
            c => {
                text.push(c);
                i += 1;
            }
        }
    }
    tokens.push(Token::text(Kind::Str, Some(text)));
    i
}
