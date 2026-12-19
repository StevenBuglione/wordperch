use crate::lexer::{Kind, Token};
use crate::value::number_text;

pub(crate) const NESTING_LIMIT: usize = 128;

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
    fn height(&self) -> usize {
        match self {
            Node::Comp(_, children) | Node::Arr(children) => 1 + children.iter().map(Node::height).max().unwrap_or(0),
            Node::Obj(pairs) => 1 + pairs.iter().map(|(_, n)| n.height()).max().unwrap_or(0),
            Node::Str(_) | Node::Num(_) | Node::Bool(_) | Node::Null | Node::Ref(_) => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dynamic;

#[derive(Debug)]
pub(crate) struct RawStatement {
    pub(crate) id: String,
    pub(crate) state: bool,
    pub(crate) tokens: Vec<Token>,
}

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

pub(crate) fn split(tokens: &[Token]) -> Vec<RawStatement> {
    let kind = |i: usize| tokens.get(i).map_or(Kind::Eof, |t| t.kind);
    let skip_line = |mut pos: usize| {
        while pos < tokens.len() && !matches!(kind(pos), Kind::Newline | Kind::Eof) {
            pos += 1;
        }
        pos
    };
    let (mut statements, mut pos) = (Vec::new(), 0);
    let mut peek = Peek {
        from: 0,
        kind: Kind::Eof,
    };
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
        let id = tokens.get(pos).and_then(|t| t.text.clone()).unwrap_or_default();
        let (expr, next) = expression(tokens, pos + 2, &mut peek);
        pos = next;
        if !expr.is_empty() {
            statements.push(RawStatement {
                id,
                state: id_kind == Kind::StateVar,
                tokens: expr,
            });
        }
    }
}

struct Peek {
    from: usize,
    kind: Kind,
}

impl Peek {
    fn past_newlines(&mut self, tokens: &[Token], from: usize) {
        let kind = |i: usize| tokens.get(i).map_or(Kind::Eof, |t| t.kind);
        self.from = from;
        while kind(self.from) == Kind::Newline {
            self.from += 1;
        }
        self.kind = kind(self.from);
    }
}

fn expression(tokens: &[Token], from: usize, peek: &mut Peek) -> (Vec<Token>, usize) {
    let kind = |i: usize| tokens.get(i).map_or(Kind::Eof, |t| t.kind);
    let (mut expr, mut depth, mut ternary, mut pos) = (Vec::new(), 0usize, 0usize, from);
    while pos < tokens.len() && kind(pos) != Kind::Eof {
        let tt = kind(pos);
        if tt == Kind::Newline && depth == 0 && ternary == 0 {
            if peek.from <= pos {
                peek.past_newlines(tokens, pos + 1);
            }
            if peek.kind != Kind::Question && (peek.kind != Kind::Colon || ternary == 0) {
                break;
            }
        } else if tt != Kind::Newline {
            (depth, ternary) = nest(tt, depth, ternary);
            if let Some(token) = tokens.get(pos) {
                expr.push(token.clone());
            }
        }
        pos += 1;
    }
    (expr, pos)
}

fn nest(tt: Kind, depth: usize, ternary: usize) -> (usize, usize) {
    if is_open(tt) {
        (depth + 1, ternary)
    } else if is_close(tt) && depth > 0 {
        (depth - 1, ternary)
    } else if tt == Kind::Question && depth == 0 {
        (depth, ternary + 1)
    } else if tt == Kind::Colon && depth == 0 && ternary > 0 {
        (depth, ternary - 1)
    } else {
        (depth, ternary)
    }
}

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
        self.tokens.get(i).and_then(|t| t.text.clone()).ok_or(Dynamic)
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

    fn cut(&mut self) -> Node {
        self.too_deep = true;
        let (mut nested, mut ternaries) = (0usize, 0usize);
        while self.pos < self.tokens.len() {
            let Some(next) = cut_step(self.cur(), nested, ternaries) else {
                return Node::Null;
            };
            (nested, ternaries) = next;
            self.pos += 1;
        }
        Node::Null
    }

    fn prefix(&mut self, depth: usize) -> Result<Node, Dynamic> {
        let i = self.pos;
        let next_is_call = self.kind(i + 1) == Kind::LParen;
        let node = match self.cur() {
            Kind::Str => Node::Str(self.text(i)?),
            Kind::Num => Node::Num(self.tokens.get(i).map_or(0.0, |t| t.number)),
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
            Kind::Newline
            | Kind::RParen
            | Kind::RBrack
            | Kind::RBrace
            | Kind::Comma
            | Kind::Colon
            | Kind::Equals
            | Kind::EqEq
            | Kind::NotEq
            | Kind::Greater
            | Kind::GreaterEq
            | Kind::Less
            | Kind::LessEq
            | Kind::And
            | Kind::Or
            | Kind::Dot
            | Kind::Question
            | Kind::Plus
            | Kind::Star
            | Kind::Slash
            | Kind::Percent
            | Kind::Null
            | Kind::Type
            | Kind::Ident
            | Kind::Eof => Node::Null,
        };
        self.pos += 1;
        Ok(node)
    }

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
            let Some(token) = self.tokens.get(self.pos) else {
                break;
            };
            let key = match token.kind {
                Kind::Str | Kind::Type | Kind::Ident => token.text.clone().ok_or(Dynamic)?,
                Kind::Num => number_text(token.number),
                Kind::StateVar => token
                    .text
                    .as_deref()
                    .unwrap_or("$")
                    .get(1..)
                    .unwrap_or_default()
                    .to_owned(),
                Kind::Newline
                | Kind::LParen
                | Kind::RParen
                | Kind::LBrack
                | Kind::RBrack
                | Kind::LBrace
                | Kind::RBrace
                | Kind::Comma
                | Kind::Colon
                | Kind::Equals
                | Kind::EqEq
                | Kind::NotEq
                | Kind::Not
                | Kind::Greater
                | Kind::GreaterEq
                | Kind::Less
                | Kind::LessEq
                | Kind::And
                | Kind::Or
                | Kind::Dot
                | Kind::Question
                | Kind::Plus
                | Kind::Minus
                | Kind::Star
                | Kind::Slash
                | Kind::Percent
                | Kind::True
                | Kind::False
                | Kind::Null
                | Kind::BuiltinCall
                | Kind::Eof => "?".to_owned(),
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

fn cut_step(k: Kind, nested: usize, ternaries: usize) -> Option<(usize, usize)> {
    if is_open(k) {
        Some((nested + 1, ternaries))
    } else if is_close(k) {
        Some((nested.checked_sub(1)?, ternaries))
    } else if nested > 0 {
        Some((nested, ternaries))
    } else if k == Kind::Comma {
        None
    } else if k == Kind::Question {
        Some((nested, ternaries + 1))
    } else if k == Kind::Colon {
        Some((nested, ternaries.checked_sub(1)?))
    } else {
        Some((nested, ternaries))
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
        Kind::Newline
        | Kind::LParen
        | Kind::RParen
        | Kind::RBrack
        | Kind::LBrace
        | Kind::RBrace
        | Kind::Comma
        | Kind::Colon
        | Kind::Equals
        | Kind::Not
        | Kind::Str
        | Kind::Num
        | Kind::True
        | Kind::False
        | Kind::Null
        | Kind::StateVar
        | Kind::Type
        | Kind::Ident
        | Kind::BuiltinCall
        | Kind::Eof => 0,
    }
}
