//! What openui-lang does to a program before it reads tokens: trimming JavaScript's white space, removing `#` and
//! `//` comments line by line, and closing what an unfinished program left open (`ParserPreprocess`, `Statements`).

/// JavaScript's white space and line terminators (`JsCoercion.isJsWs`).
pub(crate) fn is_js_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}')
        || matches!(c, '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// The program the parser reads: trimmed, comments removed, trimmed again. Code fences are refused before this.
pub(crate) fn preprocess(input: &str) -> String {
    trim(&strip_comments(trim(input))).to_owned()
}

/// Removes a `//` or `#` comment from each line, with the white space before it, outside quotes. A quote left open
/// carries over to the next line, as the library's `CommentState` does.
fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut quote: Option<char> = None;
    let mut lines = input.split('\n').peekable();
    while let Some(line) = lines.next() {
        strip_line(line, &mut quote, &mut out);
        if lines.peek().is_some() {
            out.push('\n');
        }
    }
    out
}

fn strip_line(line: &str, quote: &mut Option<char>, out: &mut String) {
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = *quote {
            if c == '\\' && chars.peek().is_some() {
                chars.next();
            } else if c == q {
                *quote = None;
            }
            continue;
        }
        if c == '"' || c == '\'' {
            *quote = Some(c);
        } else if c == '#' || c == '/' && line[i + 1..].starts_with('/') {
            out.push_str(line[..i].trim_end_matches(is_js_space));
            return;
        }
    }
    out.push_str(line);
}

/// Whether the program leaves a quote or a bracket open (`Statements.autoClose`), and the program with them closed.
/// A closer that doesn't match the innermost opener is ignored.
pub(crate) fn auto_close(input: &str) -> (String, bool) {
    let mut stack = Vec::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in input.chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' && quote.is_some() {
            escaped = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if matches!(c, '(' | '[' | '{') {
            stack.push(c);
        } else if matches!(
            (stack.last(), c),
            (Some('('), ')') | (Some('['), ']') | (Some('{'), '}')
        ) {
            stack.pop();
        }
    }
    if quote.is_none() && stack.is_empty() {
        return (input.to_owned(), false);
    }
    let mut out = input.to_owned();
    if let Some(q) = quote {
        if escaped {
            out.push('\\');
        }
        out.push(q);
    }
    for open in stack.iter().rev() {
        out.push(match open {
            '(' => ')',
            '[' => ']',
            _ => '}',
        });
    }
    (out, true)
}
