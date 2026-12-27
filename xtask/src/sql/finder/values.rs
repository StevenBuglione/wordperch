use std::collections::BTreeMap;

use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Expr, ExprLit, ExprMacro, Lit, Macro, Token};

use crate::sql::template::Piece;

#[derive(Clone)]
pub(super) enum Local {
    Literals {
        texts: Vec<(String, proc_macro2::Span)>,
        group: Option<String>,
    },
    Variants(Vec<Vec<Piece>>),
}

impl Local {
    pub(super) fn literals(texts: Vec<(String, proc_macro2::Span)>) -> Self {
        Local::Literals { texts, group: None }
    }

    pub(super) fn key(&self, name: &str) -> String {
        match self {
            Local::Literals { group: Some(group), .. } => group.clone(),
            Local::Literals { group: None, .. } | Local::Variants(_) => name.to_owned(),
        }
    }

    pub(super) fn choices(&self) -> Vec<Vec<Piece>> {
        match self {
            Local::Literals { texts, .. } => texts.iter().map(|(t, _)| vec![Piece::Text(t.clone())]).collect(),
            Local::Variants(variants) => variants.clone(),
        }
    }
}

pub(super) type Expansions = BTreeMap<String, (String, Vec<Vec<Piece>>)>;

pub(super) fn variant(
    pieces: &[Piece],
    keys: &[(String, usize)],
    locals: &Expansions,
    mut combination: usize,
) -> Vec<Piece> {
    let mut chosen = BTreeMap::new();
    for (key, count) in keys {
        chosen.insert(key.clone(), combination % count);
        combination /= count;
    }
    let mut out = Vec::new();
    for piece in pieces {
        let Piece::Local(name) = piece else {
            out.push(piece.clone());
            continue;
        };
        let choice = locals
            .get(name)
            .and_then(|(key, choices)| choices.get(*chosen.get(key)?));
        out.extend(choice.into_iter().flatten().cloned());
    }
    out
}

pub(super) fn bound(pat: &syn::Pat) -> Option<String> {
    if let syn::Pat::Ident(ident) = pat {
        return Some(ident.ident.to_string());
    }
    let syn::Pat::Type(typed) = pat else {
        return None;
    };
    bound(&typed.pat)
}

pub(super) fn looped(pat: &syn::Pat, expr: &Expr) -> Vec<(String, Option<Local>)> {
    let names: Vec<(String, Option<usize>)> = if let syn::Pat::Tuple(tuple) = pat {
        tuple
            .elems
            .iter()
            .enumerate()
            .filter_map(|(i, item)| bound(item).map(|name| (name, Some(i))))
            .collect()
    } else {
        bound(pat).map(|name| (name, None)).into_iter().collect()
    };
    let Expr::Array(array) = unwrapped(expr) else {
        return names.into_iter().map(|(name, _)| (name, None)).collect();
    };
    let start = array.span().start();
    let group = format!("for@{}:{}", start.line, start.column);
    let texts = |index: Option<usize>| {
        array
            .elems
            .iter()
            .map(|item| match (item, index) {
                (Expr::Tuple(tuple), Some(i)) => tuple.elems.iter().nth(i).and_then(|item| text(unwrapped(item))),
                (other, None) => text(unwrapped(other)),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(|texts| Local::Literals {
                texts,
                group: Some(group.clone()),
            })
    };
    names.into_iter().map(|(name, index)| (name, texts(index))).collect()
}

pub(super) fn placeholders(expr: &Expr) -> Option<Local> {
    let Expr::MethodCall(call) = expr else { return None };
    let Expr::Macro(ExprMacro { mac, .. }) = unwrapped(&call.receiver) else {
        return None;
    };
    let first = mac.tokens.clone().into_iter().next()?;
    (call.method == "join" && mac.path.is_ident("vec") && first.to_string() == "\"?\"")
        .then(|| Local::literals(vec![("?".into(), mac.span())]))
}

pub(super) fn unwrapped(expr: &Expr) -> &Expr {
    if let Expr::Reference(r) = expr {
        return unwrapped(&r.expr);
    }
    if let Expr::Paren(p) = expr {
        return unwrapped(&p.expr);
    }
    if let Expr::Group(g) = expr {
        return unwrapped(&g.expr);
    }
    if let Expr::Unary(u) = expr
        && matches!(u.op, syn::UnOp::Deref(_))
    {
        return unwrapped(&u.expr);
    }
    expr
}

pub(super) fn choices(body: &syn::Block) -> Option<Vec<String>> {
    let [syn::Stmt::Expr(Expr::Match(choice), None)] = body.stmts.as_slice() else {
        return None;
    };
    choice
        .arms
        .iter()
        .map(|arm| text(unwrapped(&arm.body)).map(|(text, _)| text))
        .collect()
}

pub(super) fn text(expr: &Expr) -> Option<(String, proc_macro2::Span)> {
    if let Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) = expr {
        return Some((s.value(), s.span()));
    }
    let Expr::Macro(ExprMacro { mac, .. }) = expr else {
        return None;
    };
    concat(mac)
}

pub(super) fn lazily_formatted(expr: &Expr) -> Option<&Macro> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(made) = &*call.func else { return None };
    let names: Vec<String> = made
        .path
        .segments
        .iter()
        .rev()
        .take(2)
        .map(|s| s.ident.to_string())
        .collect();
    if names != ["new", "LazyLock"] {
        return None;
    }
    let Some(Expr::Closure(closure)) = call.args.first() else {
        return None;
    };
    let Expr::Block(block) = &*closure.body else {
        return formatted(&closure.body);
    };
    match block.block.stmts.as_slice() {
        [syn::Stmt::Expr(last, None)] => formatted(last),
        [syn::Stmt::Macro(only)] if only.semi_token.is_none() => Some(&only.mac),
        _ => None,
    }
}

fn formatted(expr: &Expr) -> Option<&Macro> {
    if let Expr::Macro(ExprMacro { mac, .. }) = expr {
        Some(mac)
    } else {
        None
    }
}

pub(super) fn concat(mac: &Macro) -> Option<(String, proc_macro2::Span)> {
    if !mac.path.is_ident("concat") {
        return None;
    }
    let parts = mac
        .parse_body_with(Punctuated::<Lit, Token![,]>::parse_terminated)
        .ok()?;
    let mut sql = String::new();
    for part in &parts {
        let Lit::Str(s) = part else { return None };
        sql.push_str(&s.value());
    }
    Some((sql, mac.span()))
}
