//! Statements written as a `format!` of constants and fixed choices are still written out:
//! `format!("SELECT {COLUMNS} FROM note WHERE id=?")` names a constant, and in
//! `let others = if hooks { "" } else { "AND a.target<>'hook'" }; format!("… {others}")` each hole has a known set of
//! texts. This reads such a template into pieces; [`super::scan`] puts in the constants' text once every file is read,
//! and the local variables' texts where the statement is used.

use syn::punctuated::Punctuated;
use syn::{Expr, ExprLit, Lit, Macro, Token};

/// A piece of a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(String),
    /// A constant, with the module its path names (`notes::COLUMNS`), if any.
    Constant {
        name: String,
        module: Option<String>,
    },
    /// A local variable.
    Local(String),
}

fn capitals(name: &str) -> bool {
    name.chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// The constant an expression names: `NAME` or `path::NAME`, in capitals, as constants are written.
pub(crate) fn constant(expr: &Expr) -> Option<Piece> {
    let Expr::Path(path) = expr else { return None };
    let mut segments = path.path.segments.iter().rev();
    let name = segments.next()?.ident.to_string();
    let module = segments.next().map(|s| s.ident.to_string());
    capitals(&name).then_some(Piece::Constant { name, module })
}

/// A `format!` whose every hole is a constant, a local variable or a string literal (inline, positional or named), as
/// pieces. `None` when a hole is anything else, or has a format spec: then the statement is built at run time.
pub(crate) fn pieces(mac: &Macro) -> Option<Vec<Piece>> {
    if !mac.path.is_ident("format") {
        return None;
    }
    let args = mac
        .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
        .ok()?;
    let mut args = args.iter();
    let Some(Expr::Lit(ExprLit {
        lit: Lit::Str(template),
        ..
    })) = args.next()
    else {
        return None;
    };
    let mut positional = Vec::new();
    let mut named = Vec::new();
    for arg in args {
        match arg {
            Expr::Assign(assign) => named.push((ident(&assign.left)?, value(&assign.right)?)),
            other => positional.push(value(other)?),
        }
    }
    split(&template.value(), &positional, &named)
}

fn ident(expr: &Expr) -> Option<String> {
    let Expr::Path(path) = expr else { return None };
    path.path.get_ident().map(ToString::to_string)
}

fn value(expr: &Expr) -> Option<Piece> {
    match expr {
        Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) => Some(Piece::Text(s.value())),
        Expr::Reference(r) => value(&r.expr),
        other => constant(other).or_else(|| ident(other).map(Piece::Local)),
    }
}

/// The template's text and holes, `{{` and `}}` read as braces.
fn split(template: &str, positional: &[Piece], named: &[(String, Piece)]) -> Option<Vec<Piece>> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut next = 0;
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('{', Some('{')) | ('}', Some('}')) => {
                chars.next();
                text.push(c);
            }
            ('{', _) => {
                let hole: String = chars.by_ref().take_while(|&c| c != '}').collect();
                let piece = if hole.is_empty() {
                    next += 1;
                    positional.get(next - 1)?.clone()
                } else if let Ok(i) = hole.parse::<usize>() {
                    positional.get(i)?.clone()
                } else if let Some((_, piece)) = named.iter().find(|(name, _)| *name == hole) {
                    piece.clone()
                } else if capitals(&hole) {
                    Piece::Constant {
                        name: hole,
                        module: None,
                    }
                } else if hole.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    Piece::Local(hole)
                } else {
                    return None;
                };
                pieces.push(Piece::Text(std::mem::take(&mut text)));
                pieces.push(piece);
            }
            ('}', _) => return None,
            _ => text.push(c),
        }
    }
    pieces.push(Piece::Text(text));
    Some(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> Option<Vec<Piece>> {
        pieces(&syn::parse_str::<syn::ExprMacro>(source).ok()?.mac)
    }

    fn text(s: &str) -> Piece {
        Piece::Text(s.into())
    }

    fn constant(name: &str, module: Option<&str>) -> Piece {
        Piece::Constant {
            name: name.into(),
            module: module.map(Into::into),
        }
    }

    #[test]
    fn constants_locals_and_literals_are_pieces() {
        assert_eq!(
            read(r#"format!("SELECT {COLUMNS} FROM {table} WHERE {} AND {x} {{}}", notes::WHERE, x = "y")"#),
            Some(vec![
                text("SELECT "),
                constant("COLUMNS", None),
                text(" FROM "),
                Piece::Local("table".into()),
                text(" WHERE "),
                constant("WHERE", Some("notes")),
                text(" AND "),
                text("y"),
                text(" {}"),
            ])
        );
    }

    #[test]
    fn another_expression_or_a_format_spec_is_not() {
        assert_eq!(read(r#"format!("SELECT 1 FROM {}", table.name())"#), None);
        assert_eq!(read(r#"format!("SELECT {COLUMNS:?} FROM t")"#), None);
        assert_eq!(read(r#"concat!("SELECT 1")"#), None);
    }
}
