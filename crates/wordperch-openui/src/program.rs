//! A parsed program and its diagnostics: openui-lang's `Parser.buildResult` and `Materialize`, for the static
//! fragment. References are resolved with the library's memo, depth accounting and error replay, so that the errors,
//! unresolved names and orphaned statements come out as the library reports them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::catalog::{self, Schema};
use crate::lexer::tokenize;
use crate::parser::{self, NESTING_LIMIT, Node, Statement};
use crate::text::{auto_close, preprocess};
use crate::value::{Element, Value};

/// The program uses a part of openui-lang that WordPerch never writes and this port doesn't read: a code fence,
/// state, an operator, member or index access, a ternary, a builtin or reserved call, an action's `steps` or an
/// AST's `k`, or half a surrogate pair. The library would read it; WordPerch refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported;

/// A problem the library reports in `meta.errors`, by its wire code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    UnknownComponent,
    ExcessArgs,
    TypeMismatch,
    DepthLimit,
    NoRoot,
}

impl ErrorCode {
    /// The library's wire code, such as `unknown-component`.
    pub fn wire(self) -> &'static str {
        match self {
            ErrorCode::UnknownComponent => "unknown-component",
            ErrorCode::ExcessArgs => "excess-args",
            ErrorCode::TypeMismatch => "type-mismatch",
            ErrorCode::DepthLimit => "depth-limit",
            ErrorCode::NoRoot => "no-root",
        }
    }
}

/// What the library reports about a program besides its root (`Meta`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    /// A quote or bracket was left open.
    pub incomplete: bool,
    pub errors: Vec<ErrorCode>,
    /// Referenced names with no statement, or that refer back to themselves, in first-use order.
    pub unresolved: Vec<String>,
    /// Statements the root never reaches, in program order.
    pub orphaned: Vec<String>,
}

/// A program read the way the library reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    /// The root component, when the root statement evaluates to one (`hasRoot`).
    pub root: Option<Arc<Element>>,
    pub meta: Meta,
}

/// Reads a program as openui-lang 1.3.0 does (`Library.parse`), or refuses one outside the static fragment.
pub fn parse(program: &str) -> Result<Parsed, Unsupported> {
    if program.contains("```") {
        return Err(Unsupported);
    }
    let cleaned = preprocess(program);
    let empty = |incomplete| Parsed {
        root: None,
        meta: Meta {
            incomplete,
            ..Meta::default()
        },
    };
    if cleaned.is_empty() {
        return Ok(empty(true));
    }
    let (closed, incomplete) = auto_close(&cleaned);
    let raws = parser::split(&tokenize(&closed));
    if raws.is_empty() {
        return Ok(empty(incomplete));
    }
    let mut statements: Vec<Statement> = Vec::new();
    let mut index = HashMap::new();
    for raw in raws {
        let statement = parser::parse(raw).map_err(|_| Unsupported)?;
        if let Some(&at) = index.get(&statement.id) {
            statements[at] = statement;
        } else {
            index.insert(statement.id.clone(), statements.len());
            statements.push(statement);
        }
    }
    Ok(build(&statements, &index, incomplete))
}

/// The statement the program renders: `root`, or else the first that calls `Stack`, which is reported.
fn pick_entry(statements: &[Statement], index: &HashMap<String, usize>) -> Option<(usize, bool)> {
    if let Some(&at) = index.get("root") {
        return Some((at, false));
    }
    statements
        .iter()
        .position(|s| matches!(&s.expr, Node::Comp(name, _) if name == "Stack"))
        .map(|at| (at, true))
}

fn resolves_to_component(start: &Node, statements: &[Statement], index: &HashMap<String, usize>) -> bool {
    let mut node = Some(start);
    let mut seen = HashSet::new();
    while let Some(Node::Ref(name)) = node {
        if !seen.insert(name.as_str()) {
            break;
        }
        node = index.get(name).map(|&at| &statements[at].expr);
    }
    matches!(node, Some(Node::Comp(..)))
}

fn build(statements: &[Statement], index: &HashMap<String, usize>, incomplete: bool) -> Parsed {
    let entry = pick_entry(statements, index);
    let mut cx = Materializer::new(statements, index);
    cx.current = entry.map(|(at, _)| statements[at].id.clone());
    for statement in statements.iter().filter(|s| s.too_deep) {
        cx.depth_failure(&statement.id);
    }
    let mut root = None;
    if let Some((at, _)) = entry
        && let Value::Element(element) = cx.value(&statements[at].expr, 0)
    {
        root = Some(element);
    }
    match entry {
        None => cx.errors.push(ErrorCode::NoRoot),
        Some((at, fallback)) => {
            if root.is_none() && !resolves_to_component(&statements[at].expr, statements, index) || fallback {
                cx.errors.push(ErrorCode::NoRoot);
            }
        }
    }
    let orphaned = match entry {
        Some((at, _)) => statements
            .iter()
            .enumerate()
            .filter(|&(i, s)| i != at && !cx.reached_names.contains(s.id.as_str()))
            .map(|(_, s)| s.id.clone())
            .collect(),
        None => Vec::new(),
    };
    let mut seen = HashSet::new();
    let unresolved = cx
        .unres
        .iter()
        .filter(|name| seen.insert(name.as_str()))
        .cloned()
        .collect();
    Parsed {
        root,
        meta: Meta {
            incomplete,
            errors: cx.errors,
            unresolved,
            orphaned,
        },
    }
}

/// A reference resolved once, kept for its next use (`MaterializeCtx.Entry`).
#[derive(Clone)]
struct Memo {
    value: Value,
    height: usize,
    clean: bool,
    limited: bool,
    errors: (usize, usize),
    clean_spans: Vec<(usize, usize)>,
    unres: (usize, usize),
}

/// A reference being resolved (`MaterializeCtx.Frame`).
struct Frame {
    err_start: usize,
    unres_start: usize,
    cycle: bool,
    limited: bool,
    clean_spans: Vec<(usize, usize)>,
}

impl Frame {
    fn add_span(&mut self, start: usize, end: usize) {
        if start != end {
            self.clean_spans.push((start, end));
        }
    }
}

struct Materializer<'a> {
    statements: &'a [Statement],
    index: &'a HashMap<String, usize>,
    reached_names: HashSet<&'a str>,
    errors: Vec<ErrorCode>,
    unres: Vec<String>,
    visited: HashSet<&'a str>,
    current: Option<String>,
    memo: HashMap<&'a str, Memo>,
    limited: HashMap<(&'a str, usize), Memo>,
    frames: Vec<Frame>,
    reached: usize,
    depth_reported: HashSet<String>,
}

impl<'a> Materializer<'a> {
    fn new(statements: &'a [Statement], index: &'a HashMap<String, usize>) -> Self {
        Self {
            statements,
            index,
            reached_names: HashSet::new(),
            errors: Vec::new(),
            unres: Vec::new(),
            visited: HashSet::new(),
            current: None,
            memo: HashMap::new(),
            limited: HashMap::new(),
            frames: Vec::new(),
            reached: 0,
            depth_reported: HashSet::new(),
        }
    }

    fn depth_failure(&mut self, statement: &str) {
        if let Some(frame) = self.frames.last_mut() {
            frame.limited = true;
        }
        if self.depth_reported.insert(statement.to_owned()) {
            self.errors.push(ErrorCode::DepthLimit);
        }
    }

    fn depth_failure_here(&mut self) {
        let current = self.current.clone().unwrap_or_default();
        self.depth_failure(&current);
    }

    /// A node's value at a nesting depth (`Materialize.materializeValue`).
    fn value(&mut self, node: &'a Node, depth: usize) -> Value {
        if depth >= NESTING_LIMIT {
            self.depth_failure_here();
            return Value::Null;
        }
        self.reached = self.reached.max(depth);
        match node {
            Node::Ref(name) => self.resolve(name, depth),
            Node::Str(s) => Value::String(s.as_str().into()),
            Node::Num(n) => Value::Number(*n),
            Node::Bool(b) => Value::Bool(*b),
            Node::Null => Value::Null,
            Node::Arr(items) => self.array(items, depth),
            Node::Obj(pairs) => self.object(pairs, depth),
            Node::Comp(name, args) => self.component(name, args, depth),
        }
    }

    /// An array's items. A component or reference that comes out `null` is left out.
    fn array(&mut self, items: &'a [Node], depth: usize) -> Value {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let value = self.value(item, depth + 1);
            if matches!(value, Value::Null) && matches!(item, Node::Comp(..) | Node::Ref(_)) {
                continue;
            }
            out.push(value);
        }
        Value::Array(out.into())
    }

    /// An object, its keys in JavaScript's order: array indices ascending, then the rest as first written.
    fn object(&mut self, pairs: &'a [(String, Node)], depth: usize) -> Value {
        let mut out: Vec<(String, Value)> = Vec::with_capacity(pairs.len());
        for (key, node) in pairs {
            let value = self.value(node, depth + 1);
            if key == "__proto__" {
                continue;
            }
            match out.iter_mut().find(|(k, _)| k == key) {
                Some(slot) => slot.1 = value,
                None => out.push((key.clone(), value)),
            }
        }
        let (mut indices, names): (Vec<_>, Vec<_>) = out.into_iter().partition(|(key, _)| array_index(key).is_some());
        indices.sort_by_key(|(key, _)| array_index(key));
        indices.extend(names);
        Value::Object(indices.into())
    }

    /// A component (`Materialize.element`): each param's value, checked against its schema. A value of the wrong
    /// type is reported and left out; arguments past the params are reported and never read.
    fn component(&mut self, name: &str, args: &'a [Node], depth: usize) -> Value {
        let Some(params) = catalog::params(name) else {
            self.errors.push(ErrorCode::UnknownComponent);
            return Value::Null;
        };
        let mut props = Vec::with_capacity(params.len());
        for ((param, schema), arg) in params.iter().zip(args) {
            let value = self.value(arg, depth + 1);
            if fits(&value, *schema) {
                props.push(((*param).to_owned(), value));
            } else {
                self.errors.push(ErrorCode::TypeMismatch);
            }
        }
        if args.len() > params.len() {
            self.errors.push(ErrorCode::ExcessArgs);
        }
        Value::Element(Arc::new(Element {
            name: name.to_owned(),
            props,
        }))
    }

    /// A reference (`Materialize.resolveRef`): a missing name or one being resolved is unresolved.
    fn resolve(&mut self, name: &'a str, depth: usize) -> Value {
        let statements = self.statements;
        let target = self.index.get(name).map(|&at| &statements[at]);
        let Some(target) = target.filter(|_| !self.visited.contains(name)) else {
            if target.is_some()
                && let Some(frame) = self.frames.last_mut()
            {
                frame.cycle = true;
            }
            self.unres.push(name.to_owned());
            return Value::Null;
        };
        self.reached_names.insert(&target.id);
        if depth >= NESTING_LIMIT {
            self.depth_failure_here();
            return Value::Null;
        }
        let hit = self
            .memo
            .get(name)
            .or_else(|| self.limited.get(&(name, depth)))
            .cloned();
        match hit {
            Some(hit) => self.reuse(&hit, depth),
            None => self.compute(&target.id, &target.expr, depth),
        }
    }

    fn reuse(&mut self, hit: &Memo, depth: usize) -> Value {
        if !hit.limited && depth + hit.height > NESTING_LIMIT {
            self.depth_failure_here();
            return Value::Null;
        }
        if !hit.clean {
            self.replay(hit);
        }
        if hit.limited
            && let Some(frame) = self.frames.last_mut()
        {
            frame.limited = true;
        }
        self.reached = self.reached.max(depth + hit.height - 1);
        hit.value.clone()
    }

    /// Repeats what resolving a reference reported, but for depth failures and what was reported cleanly.
    fn replay(&mut self, hit: &Memo) {
        let mut spans = hit.clean_spans.iter().peekable();
        let mut i = hit.errors.0;
        while i < hit.errors.1 {
            if let Some(&&(start, end)) = spans.peek()
                && i == start
            {
                i = end;
                spans.next();
                continue;
            }
            if self.errors[i] != ErrorCode::DepthLimit {
                self.errors.push(self.errors[i]);
            }
            i += 1;
        }
        for j in hit.unres.0..hit.unres.1 {
            self.unres.push(self.unres[j].clone());
        }
    }

    fn compute(&mut self, name: &'a str, target: &'a Node, depth: usize) -> Value {
        self.frames.push(Frame {
            err_start: self.errors.len(),
            unres_start: self.unres.len(),
            cycle: false,
            limited: false,
            clean_spans: Vec::new(),
        });
        self.visited.insert(name);
        let previous = self.current.replace(name.to_owned());
        let reached_before = self.reached;
        self.reached = depth;
        let result = self.value(target, depth + 1);
        self.current = previous;
        self.visited.remove(name);
        let frame = self.frames.pop().unwrap_or_else(|| unreachable!("pushed above"));
        let height = self.reached - depth + 1;
        self.reached = self.reached.max(reached_before);
        let clean = self.unres.len() == frame.unres_start && !frame.cycle;
        if !frame.cycle {
            let memo = Memo {
                value: result.clone(),
                height,
                clean,
                limited: frame.limited,
                errors: (frame.err_start, self.errors.len()),
                clean_spans: if clean { Vec::new() } else { frame.clean_spans.clone() },
                unres: (frame.unres_start, self.unres.len()),
            };
            if frame.limited {
                self.limited.insert((name, depth), memo);
            } else {
                self.memo.insert(name, memo);
            }
        }
        let end = self.errors.len();
        if let Some(parent) = self.frames.last_mut() {
            parent.cycle |= frame.cycle;
            parent.limited |= frame.limited;
            if clean {
                parent.add_span(frame.err_start, end);
            } else {
                for &(start, end) in &frame.clean_spans {
                    parent.add_span(start, end);
                }
            }
        }
        result
    }
}

/// Whether a value fits a param's schema (`SchemaValidation.validate`). `null` fits every param.
fn fits(value: &Value, schema: Schema) -> bool {
    matches!(
        (value, schema),
        (Value::Null, _) | (Value::String(_), Schema::String) | (Value::Array(_), Schema::Array)
    )
}

/// A key that JavaScript orders as an array index (`ObjectBuilder.isArrayIndex`).
fn array_index(key: &str) -> Option<u64> {
    let canonical = !key.is_empty()
        && key.len() <= 10
        && key.bytes().all(|b| b.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'));
    canonical
        .then(|| key.parse::<u64>().ok())
        .flatten()
        .filter(|&n| n < 0xFFFF_FFFF)
}
