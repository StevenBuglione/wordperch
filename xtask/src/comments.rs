use std::io::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, bail};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Language {
    Rust,
    Dart,
    Kotlin,
    Swift,
}

impl Language {
    fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "rs" => Some(Self::Rust),
            "dart" => Some(Self::Dart),
            "kt" | "kts" => Some(Self::Kotlin),
            "swift" => Some(Self::Swift),
            _ => None,
        }
    }
}

pub(crate) fn run(strip: bool) -> anyhow::Result<()> {
    let root = crate::contract::root();
    let mut offending = Vec::new();
    for path in tracked(&root)? {
        let Some(language) = Language::of(&path) else { continue };
        let full = root.join(&path);
        let source = std::fs::read_to_string(&full).with_context(|| format!("reading {}", path.display()))?;
        let spans = comments(language, &source).with_context(|| format!("lexing {}", path.display()))?;
        let attributes = if language == Language::Rust {
            doc_attributes(&source).with_context(|| format!("lexing {}", path.display()))?
        } else {
            0
        };
        if spans.is_empty() && attributes == 0 {
            continue;
        }
        if strip && !spans.is_empty() {
            std::fs::write(&full, without(&source, &spans))?;
        }
        offending.push((path, spans.len() + attributes));
    }
    if strip {
        writeln!(
            std::io::stderr(),
            "comments: removed comments from {} files",
            offending.len()
        )?;
        return Ok(());
    }
    if offending.is_empty() {
        writeln!(
            std::io::stderr(),
            "comments: no comments in Rust, Dart, Kotlin or Swift sources"
        )?;
        return Ok(());
    }
    for (path, count) in &offending {
        writeln!(std::io::stderr(), "comments: {}: {count} comments", path.display())?;
    }
    bail!("comments are not allowed: name things clearly, and put rationale in docs/ or tests")
}

fn tracked(root: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let listed = Command::new("git")
        .args(["ls-files", "-z", "--", "*.rs", "*.dart", "*.kt", "*.kts", "*.swift"])
        .current_dir(root)
        .output()
        .context("running git ls-files")?;
    if !listed.status.success() {
        let mut found = Vec::new();
        walk(root, root, &mut found)?;
        found.sort();
        return Ok(found);
    }
    Ok(listed
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| PathBuf::from(String::from_utf8_lossy(p).into_owned()))
        .filter(|p| root.join(p).exists())
        .collect())
}

const SKIPPED: [&str; 8] = [
    "target",
    "build",
    "node_modules",
    "Pods",
    "ephemeral",
    "generated",
    ".dart_tool",
    ".gradle",
];

const CHECKED: [&str; 5] = ["rs", "dart", "kt", "kts", "swift"];

fn walk(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.file_type()?.is_dir() {
            if !name.starts_with('.') && !SKIPPED.contains(&name.as_ref()) {
                walk(root, &path, found)?;
            }
        } else if path.extension().is_some_and(|e| CHECKED.iter().any(|c| e == *c)) {
            found.push(path.strip_prefix(root)?.to_path_buf());
        }
    }
    Ok(())
}

fn doc_attributes(source: &str) -> anyhow::Result<usize> {
    use ra_ap_rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
    let start = ra_ap_rustc_lexer::strip_shebang(source).unwrap_or(0);
    let mut at = start;
    let mut significant = Vec::new();
    for token in tokenize(&source[start..], FrontmatterAllowed::No) {
        let len = usize::try_from(token.len)?;
        if !matches!(
            token.kind,
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            significant.push((token.kind, &source[at..at + len]));
        }
        at += len;
    }
    let outer = significant
        .windows(4)
        .filter(|w| {
            matches!(
                w,
                [
                    (TokenKind::Pound, _),
                    (TokenKind::OpenBracket, _),
                    (_, "doc"),
                    (TokenKind::Eq, _)
                ]
            )
        })
        .count();
    let inner = significant
        .windows(5)
        .filter(|w| {
            matches!(
                w,
                [
                    (TokenKind::Pound, _),
                    (TokenKind::Bang, _),
                    (TokenKind::OpenBracket, _),
                    (_, "doc"),
                    (TokenKind::Eq, _)
                ]
            )
        })
        .count();
    Ok(outer + inner)
}

pub(crate) fn comments(language: Language, source: &str) -> anyhow::Result<Vec<Range<usize>>> {
    match language {
        Language::Rust => rust(source),
        Language::Dart | Language::Kotlin | Language::Swift => {
            let mut lexer = Lexer {
                text: source.as_bytes(),
                at: 0,
                language,
                found: Vec::new(),
            };
            lexer.code(None)?;
            Ok(lexer.found)
        }
    }
}

fn rust(source: &str) -> anyhow::Result<Vec<Range<usize>>> {
    use ra_ap_rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
    let mut found = Vec::new();
    let mut at = ra_ap_rustc_lexer::strip_shebang(source).unwrap_or(0);
    for token in tokenize(&source[at..], FrontmatterAllowed::No) {
        let len = usize::try_from(token.len)?;
        if matches!(
            token.kind,
            TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            found.push(at..at + len);
        }
        at += len;
    }
    Ok(found)
}

struct Lexer<'a> {
    text: &'a [u8],
    at: usize,
    language: Language,
    found: Vec<Range<usize>>,
}

impl Lexer<'_> {
    fn peek(&self, offset: usize) -> u8 {
        self.text.get(self.at + offset).copied().unwrap_or(0)
    }

    fn starts(&self, pattern: &[u8]) -> bool {
        self.text.get(self.at..).is_some_and(|rest| rest.starts_with(pattern))
    }

    fn code(&mut self, close: Option<u8>) -> anyhow::Result<()> {
        let mut depth = 0usize;
        while self.at < self.text.len() {
            if self.starts(b"//") {
                self.line_comment();
                continue;
            }
            if self.starts(b"/*") {
                self.block()?;
                continue;
            }
            let c = self.peek(0);
            let closing = close == Some(c);
            if closing && depth == 0 {
                self.at += 1;
                return Ok(());
            }
            if closing {
                depth -= 1;
            } else if matches!((close, c), (Some(b'}'), b'{') | (Some(b')'), b'(')) {
                depth += 1;
            }
            if self.string_start()? {
                continue;
            }
            self.at += 1;
        }
        if close.is_some() {
            bail!("unterminated interpolation");
        }
        Ok(())
    }

    fn line_comment(&mut self) {
        let start = self.at;
        while self.at < self.text.len() && self.peek(0) != b'\n' {
            self.at += 1;
        }
        self.found.push(start..self.at);
    }

    fn block(&mut self) -> anyhow::Result<()> {
        let start = self.at;
        let mut depth = 0usize;
        while self.at < self.text.len() {
            if self.starts(b"/*") {
                depth += 1;
                self.at += 2;
                continue;
            }
            if !self.starts(b"*/") {
                self.at += 1;
                continue;
            }
            depth -= 1;
            self.at += 2;
            if depth == 0 {
                self.found.push(start..self.at);
                return Ok(());
            }
        }
        bail!("unterminated block comment at byte {start}")
    }

    fn string_start(&mut self) -> anyhow::Result<bool> {
        match self.language {
            Language::Dart => self.dart_string(),
            Language::Kotlin => self.kotlin_string(),
            Language::Swift => self.swift_string(),
            Language::Rust => Ok(false),
        }
    }

    fn dart_string(&mut self) -> anyhow::Result<bool> {
        let raw = self.peek(0) == b'r' && matches!(self.peek(1), b'\'' | b'"') && !self.ident_before();
        let quote_at = usize::from(raw);
        let quote = self.peek(quote_at);
        if !matches!(quote, b'\'' | b'"') {
            return Ok(false);
        }
        self.at += quote_at;
        let triple = self.peek(1) == quote && self.peek(2) == quote;
        let delimiter: Vec<u8> = if triple { vec![quote; 3] } else { vec![quote] };
        self.at += delimiter.len();
        loop {
            if self.at >= self.text.len() {
                bail!("unterminated Dart string");
            }
            if self.starts(&delimiter) {
                self.at += delimiter.len();
                return Ok(true);
            }
            let c = self.peek(0);
            if !raw && c == b'\\' {
                self.at += 2;
            } else if !raw && c == b'$' && self.peek(1) == b'{' {
                self.at += 2;
                self.code(Some(b'}'))?;
            } else if !triple && c == b'\n' {
                bail!("newline in a Dart string");
            } else {
                self.at += 1;
            }
        }
    }

    fn kotlin_string(&mut self) -> anyhow::Result<bool> {
        let c = self.peek(0);
        if c == b'\'' {
            self.at += 1;
            while self.at < self.text.len() && self.peek(0) != b'\'' {
                self.at += 1 + usize::from(self.peek(0) == b'\\');
            }
            self.at += 1;
            return Ok(true);
        }
        if c != b'"' {
            return Ok(false);
        }
        let triple = self.starts(b"\"\"\"");
        self.at += if triple { 3 } else { 1 };
        loop {
            if self.at >= self.text.len() {
                bail!("unterminated Kotlin string");
            }
            if triple && self.starts(b"\"\"\"") {
                self.at += 3;
                self.skip_quotes();
                return Ok(true);
            }
            let c = self.peek(0);
            if !triple && c == b'"' {
                self.at += 1;
                return Ok(true);
            }
            if !triple && c == b'\\' {
                self.at += 2;
            } else if c == b'$' && self.peek(1) == b'{' {
                self.at += 2;
                self.code(Some(b'}'))?;
            } else {
                self.at += 1;
            }
        }
    }

    fn swift_string(&mut self) -> anyhow::Result<bool> {
        let mut hashes = 0usize;
        while self.peek(hashes) == b'#' {
            hashes += 1;
        }
        if self.peek(hashes) != b'"' {
            return Ok(false);
        }
        self.at += hashes;
        let triple = self.starts(b"\"\"\"");
        self.at += if triple { 3 } else { 1 };
        let mut closing = if triple { b"\"\"\"".to_vec() } else { b"\"".to_vec() };
        closing.extend(std::iter::repeat_n(b'#', hashes));
        let mut escape = b"\\".to_vec();
        escape.extend(std::iter::repeat_n(b'#', hashes));
        loop {
            if self.at >= self.text.len() {
                bail!("unterminated Swift string");
            }
            if self.starts(&closing) {
                self.at += closing.len();
                return Ok(true);
            }
            if self.starts(&escape) {
                self.at += escape.len();
                self.swift_escape()?;
            } else {
                self.at += 1;
            }
        }
    }

    fn skip_quotes(&mut self) {
        while self.peek(0) == b'"' {
            self.at += 1;
        }
    }

    fn swift_escape(&mut self) -> anyhow::Result<()> {
        let interpolation = self.peek(0) == b'(';
        self.at += 1;
        if interpolation {
            self.code(Some(b')'))?;
        }
        Ok(())
    }

    fn ident_before(&self) -> bool {
        self.at > 0
            && self
                .text
                .get(self.at - 1)
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'$')
    }
}

pub(crate) fn without(source: &str, spans: &[Range<usize>]) -> String {
    let mut kept = String::with_capacity(source.len());
    let mut touched = std::collections::BTreeSet::new();
    let mut last = 0;
    for span in spans {
        kept.push_str(&source[last..span.start]);
        let first = source[..span.start].matches('\n').count();
        let newlines = source[span.clone()].matches('\n').count();
        touched.extend(first..=first + newlines);
        kept.extend(std::iter::repeat_n('\n', newlines));
        last = span.end;
    }
    kept.push_str(&source[last..]);
    let ends = kept.ends_with('\n');
    let body = if ends { &kept[..kept.len() - 1] } else { kept.as_str() };
    let mut out = String::with_capacity(kept.len());
    let mut previous_blank = false;
    for (index, line) in body.split('\n').enumerate() {
        let was_touched = touched.contains(&index);
        let line = if was_touched { line.trim_end() } else { line };
        if was_touched && line.trim().is_empty() {
            continue;
        }
        let blank = line.trim().is_empty();
        if blank && previous_blank {
            continue;
        }
        previous_blank = blank;
        out.push_str(line);
        out.push('\n');
    }
    if !ends {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Language, comments, without};

    fn stripped(language: Language, source: &str) -> String {
        without(source, &comments(language, source).unwrap())
    }

    #[test]
    fn rust_keeps_strings() {
        let source = "let a = \"// not\"; let b = r#\"/* no */\"#;\n";
        assert_eq!(stripped(Language::Rust, source), source);
    }

    #[test]
    fn rust_removes_line_and_doc_comments() {
        let source = "/// doc\nfn a() {\n    let x = 1; // trailing\n    /* block */\n}\n";
        assert_eq!(stripped(Language::Rust, source), "fn a() {\n    let x = 1;\n}\n");
    }

    #[test]
    fn dart_interpolation_and_raw() {
        let source = "var a = 'x ${b(\"//\")} y'; // gone\nvar r = r'// kept';\n/* a /* nested */ b */\n";
        assert_eq!(
            stripped(Language::Dart, source),
            "var a = 'x ${b(\"//\")} y';\nvar r = r'// kept';\n"
        );
    }

    #[test]
    fn kotlin_templates_and_raw() {
        let source = "val a = \"\"\"// kept ${f(\"/*\")}\"\"\" // gone\nval c = '/'\n";
        assert_eq!(
            stripped(Language::Kotlin, source),
            "val a = \"\"\"// kept ${f(\"/*\")}\"\"\"\nval c = '/'\n"
        );
    }

    #[test]
    fn swift_raw_and_interpolation() {
        let source = "let a = #\"// kept \\#(b)\"#\nlet c = \"\\(f(\"//\"))\" // gone\n";
        assert_eq!(
            stripped(Language::Swift, source),
            "let a = #\"// kept \\#(b)\"#\nlet c = \"\\(f(\"//\"))\"\n"
        );
    }

    #[test]
    fn rust_doc_attributes_are_found_outside_strings() {
        assert_eq!(
            super::doc_attributes("#[doc = \"x\"] fn a() {} const S: &str = \"#[doc = y]\";").unwrap(),
            1
        );
        assert_eq!(super::doc_attributes("#![doc = \"x\"]").unwrap(), 1);
        assert_eq!(super::doc_attributes("#[doc(hidden)] fn a() {}").unwrap(), 0);
    }

    #[test]
    fn blank_lines_collapse_where_comments_were() {
        let source = "a\n\n// one\n\nb\n";
        assert_eq!(stripped(Language::Dart, source), "a\n\nb\n");
    }
}
