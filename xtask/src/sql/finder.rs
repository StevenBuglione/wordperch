//! The `syn` visitor behind [`super::scan`]: the statements passed to rusqlite's statement-taking calls, the
//! constants and local variables they name, and every other string literal or `format!` of constants that reads as
//! SQL. Test code (`#[cfg(test)]` items, test functions) is left out.

use std::collections::{BTreeMap, BTreeSet};

use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, ExprLit, ExprMacro, ExprMethodCall, Lit, Macro, Token};

use super::scan::{Dynamic, Part, Pending, Site, Statement, is_test};
use super::template::{self, Piece};

/// rusqlite's `Connection` (and `Transaction`) methods that take a statement first, with their number of arguments.
/// `Statement` has methods of the same names without the statement, so the count tells them apart.
const CALLS: &[(&str, usize)] = &[
    ("prepare", 1),
    ("prepare_cached", 1),
    ("execute_batch", 1),
    ("execute", 2),
    ("query_row", 3),
    ("query_one", 3),
    ("query_row_and_then", 3),
];

/// The words a statement starts with. A literal starting with one in capitals, then white space, is read as SQL.
const KEYWORDS: &[&str] = &[
    "SELECT",
    "INSERT",
    "UPDATE",
    "DELETE",
    "WITH",
    "REPLACE",
    "CREATE",
    "DROP",
    "ALTER",
    "PRAGMA",
    "BEGIN",
    "COMMIT",
    "ROLLBACK",
    "SAVEPOINT",
    "RELEASE",
    "ATTACH",
    "DETACH",
    "VACUUM",
    "ANALYZE",
    "REINDEX",
    "EXPLAIN",
];

/// Macros whose first string is a format template: a statement built at run time, not one to prepare.
const FORMATS: &[&str] = &[
    "format",
    "format_args",
    "write",
    "writeln",
    "print",
    "println",
    "eprint",
    "eprintln",
    "panic",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "unreachable",
    "todo",
    "bail",
    "anyhow",
    "ensure",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "expect",
];

/// Whether a literal reads as a statement: a keyword in capitals, then white space.
pub(crate) fn looks_like_sql(text: &str) -> bool {
    let text = text.trim_start();
    KEYWORDS.iter().any(|keyword| {
        text.strip_prefix(keyword)
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
    })
}

/// Reads one file: what it found goes into `part`.
#[derive(Default)]
pub(super) struct Finder {
    file: String,
    pub(super) part: Part,
    functions: Vec<String>,
    owner: Option<String>,
    /// The function's local statements by name, as bound so far.
    locals: BTreeMap<String, Local>,
    /// The `format!`s passed to statement-taking calls, by file, line and column.
    taken: BTreeSet<(String, usize, usize)>,
    /// Each statement's place in `found.statements`, by file, line and column.
    seen: BTreeMap<(String, usize, usize), usize>,
}

/// A local variable holding a statement or a piece of one: `let sql = format!("…{COLUMNS}…")`,
/// `let sql = if … { "…" } else { "…" }` or `for table in ["…", "…"]`.
#[derive(Clone)]
enum Local {
    /// The names one `for (a, b) in [(…), …]` binds share a group: they take their texts from the same item.
    Literals {
        texts: Vec<(String, proc_macro2::Span)>,
        group: Option<String>,
    },
    Variants(Vec<Vec<Piece>>),
}

impl Local {
    fn literals(texts: Vec<(String, proc_macro2::Span)>) -> Self {
        Local::Literals { texts, group: None }
    }

    /// Locals with the same key take the same choice.
    fn key(&self, name: &str) -> String {
        match self {
            Local::Literals { group: Some(group), .. } => group.clone(),
            _ => name.to_owned(),
        }
    }

    fn choices(&self) -> Vec<Vec<Piece>> {
        match self {
            Local::Literals { texts, .. } => texts.iter().map(|(t, _)| vec![Piece::Text(t.clone())]).collect(),
            Local::Variants(variants) => variants.clone(),
        }
    }
}

/// More variants than this, and a statement counts as built at run time.
const MOST_VARIANTS: usize = 64;

impl Finder {
    pub(super) fn new(file: String) -> Self {
        Self {
            file,
            ..Self::default()
        }
    }

    fn site(&self, span: proc_macro2::Span) -> Site {
        Site {
            file: self.file.clone(),
            line: span.start().line,
            function: self.functions.last().cloned().unwrap_or_else(|| "(module)".into()),
        }
    }

    /// A statement at `span`. Found again as a call's, it takes the call's way of preparing.
    fn statement(&mut self, span: proc_macro2::Span, sql: String, batch: bool) {
        let start = span.start();
        let key = (self.file.clone(), start.line, start.column);
        if let Some(&i) = self.seen.get(&key) {
            self.part.found.statements[i].batch &= batch;
            return;
        }
        self.seen.insert(key, self.part.found.statements.len());
        let site = self.site(span);
        self.part.found.statements.push(Statement { site, sql, batch });
    }

    /// Each variant of `pieces`, its local variables' texts put in; `None` if one isn't known.
    fn expand(&self, pieces: &[Piece]) -> Option<Vec<Vec<Piece>>> {
        let mut keys: Vec<(String, usize)> = Vec::new();
        let mut locals = BTreeMap::new();
        for piece in pieces {
            if let Piece::Local(name) = piece {
                let local = self.locals.get(name)?;
                let (key, choices) = (local.key(name), local.choices());
                if !keys.iter().any(|(k, _)| *k == key) {
                    keys.push((key.clone(), choices.len()));
                }
                locals.insert(name.clone(), (key, choices));
            }
        }
        let total = keys.iter().try_fold(1usize, |n, (_, count)| n.checked_mul(*count))?;
        if total > MOST_VARIANTS {
            return None;
        }
        let variant = |mut combination: usize| {
            let mut chosen = BTreeMap::new();
            for (key, count) in &keys {
                chosen.insert(key.clone(), combination % count);
                combination /= count;
            }
            let mut out = Vec::new();
            for piece in pieces {
                match piece {
                    Piece::Local(name) => {
                        let (key, choices) = &locals[name];
                        out.extend(choices[chosen[key]].iter().cloned());
                    }
                    other => out.push(other.clone()),
                }
            }
            out
        };
        Some((0..total).map(variant).collect())
    }

    /// What a `let` binds: written-out statements, or a `format!` of constants and known locals.
    fn local(&self, expr: &Expr) -> Option<Local> {
        let expr = unwrapped(expr);
        if let Some(literal) = text(expr) {
            return Some(Local::literals(vec![literal]));
        }
        match expr {
            Expr::Macro(ExprMacro { mac, .. }) => self.expand(&template::pieces(mac)?).map(Local::Variants),
            Expr::MethodCall(_) => placeholders(expr),
            Expr::If(choice) => {
                let (_, otherwise) = choice.else_branch.as_ref()?;
                let Expr::Block(otherwise) = &**otherwise else {
                    return None;
                };
                let literals = [&choice.then_branch, &otherwise.block].map(|block| match block.stmts.as_slice() {
                    [syn::Stmt::Expr(last, None)] => text(unwrapped(last)),
                    _ => None,
                });
                let [Some(then), Some(otherwise)] = literals else {
                    return None;
                };
                Some(Local::literals(vec![then, otherwise]))
            }
            _ => None,
        }
    }

    fn remember(&mut self, attrs: &[Attribute], name: &syn::Ident, expr: &Expr) {
        if !is_test(attrs)
            && let Some((sql, _)) = text(unwrapped(expr))
        {
            let file = self.file.clone();
            self.part
                .constants
                .entry(name.to_string())
                .or_default()
                .push((file, sql));
        }
    }

    fn function(&mut self, attrs: &[Attribute], name: String, visit: impl FnOnce(&mut Self)) {
        if is_test(attrs) {
            return;
        }
        self.functions.push(match &self.owner {
            Some(owner) => format!("{owner}::{name}"),
            None => name,
        });
        let outer = std::mem::take(&mut self.locals);
        visit(self);
        self.locals = outer;
        self.functions.pop();
    }

    fn call(&mut self, call: &ExprMethodCall) {
        let method = call.method.to_string();
        let Some(&(_, arity)) = CALLS.iter().find(|(name, _)| *name == method) else {
            return;
        };
        let Some(first) = call.args.first().filter(|_| call.args.len() == arity) else {
            return;
        };
        let batch = method == "execute_batch";
        let argument = unwrapped(first);
        if let Some((sql, span)) = text(argument) {
            self.statement(span, sql, batch);
            return;
        }
        let local = match argument {
            Expr::Path(path) => path
                .path
                .get_ident()
                .and_then(|name| self.locals.get(&name.to_string()))
                .cloned(),
            _ => None,
        };
        let variants = match (argument, local) {
            (_, Some(Local::Literals { texts, .. })) => {
                for (sql, span) in texts {
                    self.statement(span, sql, batch);
                }
                return;
            }
            (_, Some(Local::Variants(variants))) => Some(variants),
            (Expr::Macro(ExprMacro { mac, .. }), None) => template::pieces(mac).and_then(|p| self.expand(&p)),
            (other, None) => template::constant(other).map(|constant| vec![vec![constant]]),
        };
        if let Expr::Macro(ExprMacro { mac, .. }) = argument {
            self.taken.insert(self.place(mac.span()));
        }
        let site = self.site(call.method.span());
        let source = argument.span().source_text().unwrap_or_default();
        let argument = source.lines().next().unwrap_or_default().to_owned();
        match variants {
            Some(variants) => self.part.pending.push(Pending {
                site,
                variants,
                batch,
                method,
                argument,
                quiet: false,
            }),
            None => self.part.found.dynamic.push(Dynamic { site, method, argument }),
        }
    }

    /// A `format!` outside a statement-taking call whose template reads as SQL, with its variants.
    fn formatted(&self, mac: &Macro) -> Option<Vec<Vec<Piece>>> {
        if self.taken.contains(&self.place(mac.span())) {
            return None;
        }
        let pieces = template::pieces(mac)?;
        let Some(Piece::Text(start)) = pieces.first() else {
            return None;
        };
        if !looks_like_sql(start) {
            return None;
        }
        self.expand(&pieces)
    }

    fn place(&self, span: proc_macro2::Span) -> (String, usize, usize) {
        let start = span.start();
        (self.file.clone(), start.line, start.column)
    }

    /// A macro's arguments, visited as expressions, a format template left out.
    fn arguments(&mut self, mac: &Macro) {
        let name = mac
            .path
            .segments
            .last()
            .map_or_else(String::new, |s| s.ident.to_string());
        let Ok(args) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) else {
            return;
        };
        let mut template = FORMATS.contains(&name.as_str());
        for arg in &args {
            if template && matches!(arg, Expr::Lit(ExprLit { lit: Lit::Str(_), .. })) {
                template = false;
                continue;
            }
            self.visit_expr(arg);
        }
    }
}

/// The name a `let` binds, if it is one name.
fn bound(pat: &syn::Pat) -> Option<String> {
    match pat {
        syn::Pat::Ident(ident) => Some(ident.ident.to_string()),
        syn::Pat::Type(typed) => bound(&typed.pat),
        _ => None,
    }
}

/// The names a `for` binds, each with the texts it takes from an array of literals (or of tuples of them):
/// `for sql in ["…", "…"]`, `for (table, column) in [("…", "…"), …]`.
fn looped(pat: &syn::Pat, expr: &Expr) -> Vec<(String, Option<Local>)> {
    let names: Vec<(String, Option<usize>)> = match pat {
        syn::Pat::Tuple(tuple) => tuple
            .elems
            .iter()
            .enumerate()
            .filter_map(|(i, item)| bound(item).map(|name| (name, Some(i))))
            .collect(),
        other => bound(other).map(|name| (name, None)).into_iter().collect(),
    };
    let Expr::Array(array) = unwrapped(expr) else {
        return names.into_iter().map(|(name, _)| (name, None)).collect();
    };
    // The loop's place names its group.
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

/// `vec!["?"; n].join(",")`: a list of placeholders, as long as the values bound; one stands for any number.
fn placeholders(expr: &Expr) -> Option<Local> {
    let Expr::MethodCall(call) = expr else { return None };
    let Expr::Macro(ExprMacro { mac, .. }) = unwrapped(&call.receiver) else {
        return None;
    };
    let first = mac.tokens.clone().into_iter().next()?;
    (call.method == "join" && mac.path.is_ident("vec") && first.to_string() == "\"?\"")
        .then(|| Local::literals(vec![("?".into(), mac.span())]))
}

/// The expression under `&`, `*` and parentheses.
fn unwrapped(expr: &Expr) -> &Expr {
    match expr {
        Expr::Reference(r) => unwrapped(&r.expr),
        Expr::Paren(p) => unwrapped(&p.expr),
        Expr::Group(g) => unwrapped(&g.expr),
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => unwrapped(&u.expr),
        _ => expr,
    }
}

/// A string literal's text, or a `concat!` of string literals.
fn text(expr: &Expr) -> Option<(String, proc_macro2::Span)> {
    match expr {
        Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) => Some((s.value(), s.span())),
        Expr::Macro(ExprMacro { mac, .. }) => concat(mac),
        _ => None,
    }
}

fn concat(mac: &Macro) -> Option<(String, proc_macro2::Span)> {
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

impl<'ast> Visit<'ast> for Finder {
    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if !is_test(&node.attrs) {
            visit::visit_item_mod(self, node);
        }
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if is_test(&node.attrs) {
            return;
        }
        let owner = match &*node.self_ty {
            syn::Type::Path(path) => path.path.segments.last().map(|s| s.ident.to_string()),
            _ => None,
        };
        let outer = std::mem::replace(&mut self.owner, owner);
        visit::visit_item_impl(self, node);
        self.owner = outer;
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        let outer = self.owner.take();
        self.function(&node.attrs, node.sig.ident.to_string(), |me| {
            visit::visit_item_fn(me, node);
        });
        self.owner = outer;
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.function(&node.attrs, node.sig.ident.to_string(), |me| {
            visit::visit_impl_item_fn(me, node);
        });
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.function(&node.attrs, node.sig.ident.to_string(), |me| {
            visit::visit_trait_item_fn(me, node);
        });
    }

    fn visit_item_const(&mut self, node: &'ast syn::ItemConst) {
        if !is_test(&node.attrs) {
            self.remember(&node.attrs, &node.ident, &node.expr);
            visit::visit_item_const(self, node);
        }
    }

    fn visit_impl_item_const(&mut self, node: &'ast syn::ImplItemConst) {
        self.remember(&node.attrs, &node.ident, &node.expr);
        visit::visit_impl_item_const(self, node);
    }

    fn visit_item_static(&mut self, node: &'ast syn::ItemStatic) {
        if !is_test(&node.attrs) {
            self.remember(&node.attrs, &node.ident, &node.expr);
            visit::visit_item_static(self, node);
        }
    }

    fn visit_local(&mut self, node: &'ast syn::Local) {
        visit::visit_local(self, node);
        if let Some(name) = bound(&node.pat) {
            match node.init.as_ref().and_then(|init| self.local(&init.expr)) {
                Some(local) => self.locals.insert(name, local),
                None => self.locals.remove(&name),
            };
        }
    }

    fn visit_expr_for_loop(&mut self, node: &'ast syn::ExprForLoop) {
        self.visit_expr(&node.expr);
        let mut outer = Vec::new();
        for (name, local) in looped(&node.pat, &node.expr) {
            let before = match local {
                Some(local) => self.locals.insert(name.clone(), local),
                None => self.locals.remove(&name),
            };
            outer.push((name, before));
        }
        self.visit_block(&node.body);
        for (name, before) in outer {
            match before {
                Some(before) => self.locals.insert(name, before),
                None => self.locals.remove(&name),
            };
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        self.call(node);
        visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_lit(&mut self, node: &'ast ExprLit) {
        if let Lit::Str(s) = &node.lit {
            let sql = s.value();
            if looks_like_sql(&sql) {
                self.statement(s.span(), sql, true);
            }
        }
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        if let Some((sql, span)) = concat(node) {
            if looks_like_sql(&sql) {
                self.statement(span, sql, true);
            }
        } else if let Some(variants) = self.formatted(node) {
            let site = self.site(node.span());
            let (method, argument) = ("format".to_owned(), String::new());
            self.part.pending.push(Pending {
                site,
                variants,
                batch: true,
                method,
                argument,
                quiet: true,
            });
            self.arguments(node);
        } else {
            self.arguments(node);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
const COLUMNS: &str = "id, body";
const ONE: &str = concat!("SELECT ", "1");

fn read(db: &Connection, hooks: bool, table: &str) {
    db.prepare("SELECT id FROM note").unwrap();
    db.query_row(ONE, [], |r| r.get(0));
    let others = if hooks { "" } else { "AND kind<>'hook'" };
    db.prepare(&format!("SELECT {COLUMNS} FROM note WHERE id=? {others}"));
    for (name, column) in [("note", "id"), ("shelf", "shelf_id")] {
        db.execute(&format!("DELETE FROM {name} WHERE {column}=?"), [1]);
    }
    db.execute_batch(&format!("DELETE FROM {table}"));
    let statement = db.prepare("not here");
    statement.execute([1]);
}

#[cfg(test)]
mod tests {
    fn made() { db.execute_batch("CREATE TABLE note(id TEXT)"); }
}
"#;

    #[test]
    fn statements_constants_and_known_locals_are_found_and_tests_left_out() {
        let mut finder = Finder::new("crates/x/src/lib.rs".into());
        finder.visit_file(&syn::parse_file(SOURCE).unwrap());
        let mut part = finder.part;
        part.resolve();
        let mut sql: Vec<&str> = part.found.statements.iter().map(|s| s.sql.as_str()).collect();
        sql.sort_unstable();
        assert_eq!(
            sql,
            [
                "DELETE FROM note WHERE id=?",
                "DELETE FROM shelf WHERE shelf_id=?",
                // The constant where it is written, and where it is used.
                "SELECT 1",
                "SELECT 1",
                "SELECT id FROM note",
                "SELECT id, body FROM note WHERE id=? ",
                "SELECT id, body FROM note WHERE id=? AND kind<>'hook'",
                // A one-argument `prepare` is taken for rusqlite's.
                "not here",
            ]
        );
        let dynamic: Vec<_> = part
            .found
            .dynamic
            .iter()
            .map(|d| (d.site.line, d.site.function.as_str()))
            .collect();
        assert_eq!(dynamic, [(13, "read")], "the table is a parameter");
    }
}
