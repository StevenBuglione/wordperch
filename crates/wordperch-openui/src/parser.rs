//! Statements and expressions (`Statements.split`, `ExpressionParser`), ported so that every token is consumed where
//! the library consumes it. The parts of the language outside WordPerch's static fragment end the parse with
//! [`Dynamic`]: an operator, member or index access, a ternary, state, or a builtin or reserved call.

use crate::lexer::{Kind, Token};
use crate::value::number_text;

/// The library's nesting limit (`DepthKt.NESTING_LIMIT`).
pub(crate) const NESTING_LIMIT: usize = 128;

/// The library's builtin calls (`Builtins.CALLS`) and its reserved ones.
const BUILTINS: [&str; 20] = [
    "Count",
    "First",
    "Last",
    "Sum",
    "Avg",
    "Min",
    "Max",
    "Sort",
    "Filter",
    "Round",
    "Abs",
    "Floor",
    "Ceil",
    "Each",
    "Run",
    "ToAssistant",
    "OpenUrl",
    "Set",
    "Reset",
    "Action",
];
const RESERVED: [&str; 2] = ["Query", "Mutation"];

/// An expression of the static fragment.
#[derive(Debug, Clone)]
pub(crate) enum Node {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Ref(String),
    Comp(String, Vec<Node>),
    Arr(Vec<Node>),
    Obj(Vec<(String, Node)>),
}

impl Node {
    /// The library's `AstNode.height`: 0 for a leaf, one more than the highest child otherwise.
    fn height(&self) -> usize {
        match self {
            Node::Comp(_, children) | Node::Arr(children) => 1 + children.iter().map(Node::height).max().unwrap_or(0),
            Node::Obj(pairs) => 1 + pairs.iter().map(|(_, n)| n.height()).max().unwrap_or(0),
            _ => 0,
        }
    }
}

/// The program uses a part of the language WordPerch never writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dynamic;

/// One `name = expression` statement, before its expression is read.
#[derive(Debug)]
pub(crate) struct RawStatement {
    pub(crate) id: String,
    pub(crate) state: bool,
    pub(crate) tokens: Vec<Token>,
}

/// One statement read: its expression, and whether part of it lay past the nesting limit.
#[derive(Debug)]
pub(crate) struct Statement {
    pub(crate) id: String,
    pub(crate) expr: Node,
    pub(crate) too_deep: bool,
}

fn is_open(kind: Kind) -> bool {
    matches!(kind, Kind::LParen | Kind::LBrack | Kind::LBrace)
}

fn is_close(kind: Kind) -> bool {
    matches!(kind, Kind::RParen | Kind::RBrack | Kind::RBrace)
}

/// Splits tokens into statements: a name, `=`, and tokens up to a newline outside brackets and ternaries.
pub(crate) fn split(tokens: &[Token]) -> Vec<RawStatement> {
    let kind = |i: usize| tokens.get(i).map_or(Kind::Eof, |t| t.kind);
    let skip_line = |mut pos: usize| {
        while pos < tokens.len() && !matches!(kind(pos), Kind::Newline | Kind::Eof) {
            pos += 1;
        }
        pos
    };
    let (mut statements, mut pos, mut peek_from, mut peek_kind) = (Vec::new(), 0, 0, Kind::Eof);
    loop {
        while kind(pos) == Kind::Newline {
            pos += 1;
        }
        if pos >= tokens.len() || kind(pos) == Kind::Eof {
            return statements;
        }
        let id_kind = kind(pos);
        if !matches!(id_kind, Kind::Ident | Kind::Type | Kind::StateVar) || kind(pos + 1) != Kind::Equals {
            pos = skip_line(pos + 1);
            continue;
        }
        let id = tokens[pos].text.clone().unwrap_or_default();
        pos += 2;
        let (mut expr, mut depth, mut ternary) = (Vec::new(), 0usize, 0usize);
        while pos < tokens.len() && kind(pos) != Kind::Eof {
            let tt = kind(pos);
            if tt == Kind::Newline && depth == 0 && ternary == 0 {
                if peek_from <= pos {
                    peek_from = pos + 1;
                    while kind(peek_from) == Kind::Newline {
                        peek_from += 1;
                    }
                    peek_kind = kind(peek_from);
                }
                if peek_kind != Kind::Question && (peek_kind != Kind::Colon || ternary == 0) {
                    break;
                }
            } else if tt != Kind::Newline {
                if is_open(tt) {
                    depth += 1;
                } else if is_close(tt) && depth > 0 {
                    depth -= 1;
                } else if tt == Kind::Question && depth == 0 {
                    ternary += 1;
                } else if tt == Kind::Colon && depth == 0 && ternary > 0 {
                    ternary -= 1;
                }
                expr.push(tokens[pos].clone());
            }
            pos += 1;
        }
        if !expr.is_empty() {
            statements.push(RawStatement {
                id,
                state: id_kind == Kind::StateVar,
                tokens: expr,
            });
        }
    }
}

/// Reads a statement's expression. Tokens after the first expression are ignored, as the library ignores them.
pub(crate) fn parse(raw: RawStatement) -> Result<Statement, Dynamic> {
    if raw.state {
        return Err(Dynamic);
    }
    let mut parser = Parser {
        tokens: &raw.tokens,
        pos: 0,
        too_deep: false,
    };
    let expr = parser.expr(0, 0)?;
    Ok(Statement {
        id: raw.id,
        expr,
        too_deep: parser.too_deep,
    })
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    too_deep: bool,
}

impl Parser<'_> {
    fn kind(&self, i: usize) -> Kind {
        self.tokens.get(i).map_or(Kind::Eof, |t| t.kind)
    }

    fn cur(&self) -> Kind {
        self.kind(self.pos)
    }

    fn eat(&mut self, kind: Kind) {
        if self.cur() == kind {
            self.pos += 1;
        }
    }

    fn text(&self, i: usize) -> Result<String, Dynamic> {
        self.tokens[i].text.clone().ok_or(Dynamic)
    }

    fn expr(&mut self, min_prec: u8, depth: usize) -> Result<Node, Dynamic> {
        if depth >= NESTING_LIMIT {
            return Ok(self.cut());
        }
        let left = self.prefix(depth)?;
        if infix_precedence(self.cur()) > min_prec {
            if depth + left.height() + 1 > NESTING_LIMIT {
                return Ok(self.cut());
            }
            return Err(Dynamic);
        }
        Ok(left)
    }

    /// Past the nesting limit the library skips to the end of the enclosing part and reads `null` there.
    fn cut(&mut self) -> Node {
        self.too_deep = true;
        let (mut nested, mut ternaries) = (0usize, 0usize);
        while self.pos < self.tokens.len() {
            match self.cur() {
                k if is_open(k) => nested += 1,
                k if is_close(k) => {
                    if nested == 0 {
                        return Node::Null;
                    }
                    nested -= 1;
                }
                Kind::Comma if nested == 0 => return Node::Null,
                Kind::Question if nested == 0 => ternaries += 1,
                Kind::Colon if nested == 0 => {
                    if ternaries == 0 {
                        return Node::Null;
                    }
                    ternaries -= 1;
                }
                _ => {}
            }
            self.pos += 1;
        }
        Node::Null
    }

    fn prefix(&mut self, depth: usize) -> Result<Node, Dynamic> {
        let i = self.pos;
        let next_is_call = self.kind(i + 1) == Kind::LParen;
        let node = match self.cur() {
            Kind::Str => Node::Str(self.text(i)?),
            Kind::Num => Node::Num(self.tokens[i].number),
            Kind::True => Node::Bool(true),
            Kind::False => Node::Bool(false),
            Kind::LBrack => return self.list(depth, Kind::RBrack).map(Node::Arr),
            Kind::LBrace => return self.object(depth),
            Kind::Type if next_is_call => {
                let name = self.text(i)?;
                if BUILTINS.contains(&name.as_str()) && name != "Action" {
                    Node::Ref(name)
                } else if name == "Action" || RESERVED.contains(&name.as_str()) {
                    return Err(Dynamic);
                } else {
                    self.pos += 1;
                    return self.list(depth, Kind::RParen).map(|args| Node::Comp(name, args));
                }
            }
            Kind::Type | Kind::Ident | Kind::BuiltinCall if !(self.cur() == Kind::BuiltinCall && next_is_call) => {
                Node::Ref(self.text(i)?)
            }
            Kind::BuiltinCall | Kind::StateVar | Kind::Not | Kind::Minus => return Err(Dynamic),
            Kind::LParen => {
                self.pos += 1;
                let inner = self.expr(0, depth + 1)?;
                self.eat(Kind::RParen);
                return Ok(inner);
            }
            _ => Node::Null,
        };
        self.pos += 1;
        Ok(node)
    }

    /// The items of an array or the arguments of a call, from the opening token up to its closer.
    fn list(&mut self, depth: usize, close: Kind) -> Result<Vec<Node>, Dynamic> {
        self.pos += 1;
        let mut items = Vec::new();
        while !matches!(self.cur(), k if k == close || k == Kind::Eof) {
            let before = self.pos;
            items.push(self.expr(0, depth + 1)?);
            if self.pos == before {
                self.pos += 1;
            }
            self.eat(Kind::Comma);
        }
        self.eat(close);
        Ok(items)
    }

    fn object(&mut self, depth: usize) -> Result<Node, Dynamic> {
        self.pos += 1;
        let mut pairs = Vec::new();
        while !matches!(self.cur(), Kind::RBrace | Kind::Eof) {
            let token = &self.tokens[self.pos];
            let key = match token.kind {
                Kind::Str | Kind::Type | Kind::Ident => token.text.clone().ok_or(Dynamic)?,
                Kind::Num => number_text(token.number),
                Kind::StateVar => token.text.as_deref().unwrap_or("$")[1..].to_owned(),
                _ => "?".to_owned(),
            };
            if key == "steps" || key == "k" {
                return Err(Dynamic);
            }
            self.pos += 1;
            self.eat(Kind::Colon);
            pairs.push((key, self.expr(0, depth + 1)?));
            self.eat(Kind::Comma);
        }
        self.eat(Kind::RBrace);
        Ok(Node::Obj(pairs))
    }
}

fn infix_precedence(kind: Kind) -> u8 {
    match kind {
        Kind::Question => 1,
        Kind::Or => 2,
        Kind::And => 3,
        Kind::EqEq | Kind::NotEq => 4,
        Kind::Greater | Kind::Less | Kind::GreaterEq | Kind::LessEq => 5,
        Kind::Plus | Kind::Minus => 6,
        Kind::Star | Kind::Slash | Kind::Percent => 7,
        Kind::Dot | Kind::LBrack => 9,
        _ => 0,
    }
}
