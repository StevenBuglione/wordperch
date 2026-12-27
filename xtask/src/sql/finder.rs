mod values;

use std::collections::{BTreeMap, BTreeSet};

use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, ExprLit, ExprMacro, ExprMethodCall, Lit, Macro, Token};

use super::scan::{Cost, Dynamic, Part, Pending, Replanned, Site, Statement, is_test};
use super::template::{self, Piece};
use values::{Local, bound, choices, concat, lazily_formatted, looped, placeholders, text, unwrapped, variant};

const CALLS: &[(&str, usize)] = &[
    ("prepare", 1),
    ("prepare_cached", 1),
    ("execute_batch", 1),
    ("execute", 2),
    ("query_row", 3),
    ("query_row_cached", 3),
    ("query_one", 3),
    ("query_row_and_then", 3),
];

const NOT_KEPT: &[&str] = &["prepare", "query_row", "query_one", "query_row_and_then"];
const BOUND_LIMIT: &str = "LIMIT ?";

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

pub(crate) fn looks_like_sql(text: &str) -> bool {
    let text = text.trim_start();
    KEYWORDS.iter().any(|keyword| {
        text.strip_prefix(keyword)
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
    })
}

#[derive(Default)]
pub(super) struct Finder {
    file: String,
    pub(super) part: Part,
    functions: Vec<String>,
    owner: Option<String>,
    locals: BTreeMap<String, Local>,
    taken: BTreeSet<(String, usize, usize)>,
    seen: BTreeMap<(String, usize, usize), usize>,
}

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

    fn replanned(&mut self, span: proc_macro2::Span, cost: Cost) {
        let site = self.site(span);
        self.part.found.replanned.push(Replanned { site, cost });
    }

    fn statement(&mut self, span: proc_macro2::Span, sql: String, batch: bool) {
        let start = span.start();
        let key = (self.file.clone(), start.line, start.column);
        if let Some(&i) = self.seen.get(&key) {
            if let Some(statement) = self.part.found.statements.get_mut(i) {
                statement.batch &= batch;
            }
            return;
        }
        self.seen.insert(key, self.part.found.statements.len());
        let site = self.site(span);
        self.part.found.statements.push(Statement { site, sql, batch });
    }

    fn expand(&self, pieces: &[Piece]) -> Option<Vec<Vec<Piece>>> {
        let mut keys: Vec<(String, usize)> = Vec::new();
        let mut locals = BTreeMap::new();
        for piece in pieces {
            let Piece::Local(name) = piece else { continue };
            let local = self.locals.get(name)?;
            let (key, choices) = (local.key(name), local.choices());
            if !keys.iter().any(|(k, _)| *k == key) {
                keys.push((key.clone(), choices.len()));
            }
            locals.insert(name.clone(), (key, choices));
        }
        let total = keys.iter().try_fold(1usize, |n, (_, count)| n.checked_mul(*count))?;
        if total > MOST_VARIANTS {
            return None;
        }
        Some(
            (0..total)
                .map(|combination| variant(pieces, &keys, &locals, combination))
                .collect(),
        )
    }

    fn local(&self, expr: &Expr) -> Option<Local> {
        let expr = unwrapped(expr);
        if let Some(literal) = text(expr) {
            return Some(Local::literals(vec![literal]));
        }
        if let Expr::Macro(ExprMacro { mac, .. }) = expr {
            return self.expand(&template::pieces(mac)?).map(Local::Variants);
        }
        if let Expr::MethodCall(_) = expr {
            return placeholders(expr);
        }
        let Expr::If(choice) = expr else {
            return None;
        };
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

    fn built_once(&mut self, name: &syn::Ident, expr: &Expr) {
        let Some(mac) = lazily_formatted(expr) else { return };
        let Some(variants) = self.formatted(mac) else { return };
        self.taken.insert(self.place(mac.span()));
        self.part.built.insert((self.file.clone(), name.to_string()));
        let site = self.site(mac.span());
        self.part.pending.push(Pending {
            site,
            variants,
            batch: true,
            method: "LazyLock::new".to_owned(),
            argument: name.to_string(),
            quiet: false,
        });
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
        if NOT_KEPT.contains(&method.as_str()) {
            self.replanned(call.method.span(), Cost::NotKept);
        }
        let batch = method == "execute_batch";
        let argument = unwrapped(first);
        if let Some((sql, span)) = text(argument) {
            self.statement(span, sql, batch);
            return;
        }
        let local = if let Expr::Path(path) = argument {
            path.path
                .get_ident()
                .and_then(|name| self.locals.get(&name.to_string()))
                .cloned()
        } else {
            None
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
        let owner = if let syn::Type::Path(path) = &*node.self_ty {
            path.path.segments.last().map(|s| s.ident.to_string())
        } else {
            None
        };
        let outer = std::mem::replace(&mut self.owner, owner);
        visit::visit_item_impl(self, node);
        self.owner = outer;
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        if !is_test(&node.attrs)
            && let Some(texts) = choices(&node.block)
        {
            let named = self.part.choices.entry(node.sig.ident.to_string()).or_default();
            named.push((self.file.clone(), texts));
        }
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
            self.built_once(&node.ident, &node.expr);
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
            if sql.contains(BOUND_LIMIT) {
                self.replanned(s.span(), Cost::BoundLimit);
            }
            if looks_like_sql(&sql) {
                self.statement(s.span(), sql, true);
            }
        }
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        if node.tokens.to_string().contains(BOUND_LIMIT) {
            self.replanned(node.span(), Cost::BoundLimit);
        }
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
static ONCE: LazyLock<String> = LazyLock::new(|| format!("SELECT {COLUMNS} FROM once"));
static UNKNOWN: LazyLock<String> = LazyLock::new(|| format!("SELECT {ELSEWHERE} FROM once"));

fn read(db: &Connection, hooks: bool, table: &str) {
    db.prepare("SELECT id FROM note").unwrap();
    db.query_row(ONE, [], |r| r.get(0));
    let others = if hooks { "" } else { "AND kind<>'hook'" };
    db.prepare(&format!("SELECT {COLUMNS} FROM note WHERE id=? {others}"));
    for (name, column) in [("note", "id"), ("shelf", "shelf_id")] {
        db.execute(&format!("DELETE FROM {name} WHERE {column}=?"), [1]);
    }
    db.execute_batch(&format!("DELETE FROM {table}"));
    db.prepare(&ONCE);
    db.prepare(&UNKNOWN);
    db.prepare(&MISSING);
    let statement = db.prepare("not here");
    statement.execute([1]);
}

#[cfg(test)]
mod tests {
    fn made() { db.execute_batch("CREATE TABLE note(id TEXT)"); }
}
"#;

    #[test]
    fn statements_planned_on_every_call_are_found() {
        let source = r#"
fn read(db: &Connection, most: i64) {
    db.prepare_cached("SELECT id FROM note LIMIT 5");
    db.query_row_cached("SELECT id FROM note", [], |r| r.get(0));
    db.prepare_cached("SELECT id FROM note")?.query_row([], |r| r.get(0));
    db.prepare("SELECT id FROM note");
    db.query_row("SELECT id FROM note", [], |r| r.get(0));
    db.prepare_cached("SELECT id FROM note LIMIT ?");
    db.prepare_cached(&format!("SELECT {ID} FROM note LIMIT ?2"));
    sql.push_str(" LIMIT ? OFFSET ?");
}
"#;
        let mut finder = Finder::new("crates/x/src/lib.rs".into());
        finder.visit_file(&syn::parse_file(source).unwrap());
        let found: Vec<_> = finder
            .part
            .found
            .replanned
            .iter()
            .map(|r| (r.site.line, r.cost))
            .collect();
        assert_eq!(
            found,
            [
                (6, Cost::NotKept),
                (7, Cost::NotKept),
                (8, Cost::BoundLimit),
                (9, Cost::BoundLimit),
                (10, Cost::BoundLimit)
            ]
        );
    }

    #[test]
    fn a_function_that_chooses_between_written_pieces_is_followed_everywhere_alike() {
        let source = r#"
const fn inside(team: bool) -> &'static str {
    match team {
        true => "team=1",
        false => "book=1",
    }
}
fn read(db: &Connection, team: bool) {
    db.prepare_cached(&format!("SELECT 1 FROM a WHERE {inside} OR {inside}", inside = inside(team)));
    db.prepare_cached(&format!("SELECT 2 FROM {}", elsewhere(team)));
}
"#;
        let mut finder = Finder::new("crates/x/src/lib.rs".into());
        finder.visit_file(&syn::parse_file(source).unwrap());
        let mut part = finder.part;
        part.resolve();
        let sql: Vec<&str> = part.found.statements.iter().map(|s| s.sql.as_str()).collect();
        assert_eq!(
            sql,
            [
                "SELECT 1 FROM a WHERE book=1 OR book=1",
                "SELECT 1 FROM a WHERE team=1 OR team=1"
            ]
        );
        assert_eq!(part.found.dynamic.len(), 1, "nothing is known about elsewhere()");
    }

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
                "SELECT 1",
                "SELECT 1",
                "SELECT id FROM note",
                "SELECT id, body FROM note WHERE id=? ",
                "SELECT id, body FROM note WHERE id=? AND kind<>'hook'",
                "SELECT id, body FROM once",
                "not here",
            ]
        );
        let dynamic: Vec<_> = part
            .found
            .dynamic
            .iter()
            .map(|d| (d.site.line, d.site.function.as_str()))
            .collect();
        assert_eq!(
            dynamic,
            [(15, "read"), (5, "(module)"), (18, "read")],
            "the table is a parameter, a part of UNKNOWN isn't known and MISSING is never built"
        );
    }
}
