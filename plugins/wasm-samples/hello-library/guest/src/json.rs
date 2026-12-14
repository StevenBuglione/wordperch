//! A small JSON value, parser and writer: enough for the host ABI, with no dependencies.

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> &Json {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or(&Json::Null),
            _ => &Json::Null,
        }
    }
    pub fn str(&self) -> Option<&str> { if let Json::Str(s) = self { Some(s) } else { None } }
    pub fn num(&self) -> Option<f64> { if let Json::Num(n) = self { Some(*n) } else { None } }
    pub fn boolean(&self) -> bool { matches!(self, Json::Bool(true)) }
    pub fn arr(&self) -> &[Json] { if let Json::Arr(a) = self { a } else { &[] } }
    pub fn is_null(&self) -> bool { matches!(self, Json::Null) }
    pub fn text(&self, key: &str) -> String { self.get(key).str().unwrap_or("").to_string() }
    pub fn int(&self, key: &str) -> i64 { self.get(key).num().unwrap_or(0.0) as i64 }

    pub fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 { out.push_str(&(*n as i64).to_string()) } else { out.push_str(&n.to_string()) }
            }
            Json::Str(s) => quote(s, out),
            Json::Arr(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() { if i > 0 { out.push(',') } item.write(out) }
                out.push(']');
            }
            Json::Obj(fields) => {
                out.push('{');
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 { out.push(',') }
                    quote(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }

    pub fn to_string(&self) -> String { let mut s = String::new(); self.write(&mut s); s }
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Builds an object from `(key, value)` pairs.
pub fn obj(fields: Vec<(&str, Json)>) -> Json { Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect()) }
pub fn s(text: &str) -> Json { Json::Str(text.to_string()) }
pub fn n(value: f64) -> Json { Json::Num(value) }
pub fn opt_s(text: Option<&str>) -> Json { text.map(s).unwrap_or(Json::Null) }

pub fn parse(text: &str) -> Result<Json, ()> {
    let mut p = Parser { b: text.as_bytes(), i: 0 };
    let v = p.value()?;
    p.ws();
    if p.i == p.b.len() { Ok(v) } else { Err(()) }
}

struct Parser<'a> { b: &'a [u8], i: usize }

impl<'a> Parser<'a> {
    fn ws(&mut self) { while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') { self.i += 1 } }
    fn eat(&mut self, c: u8) -> Result<(), ()> { self.ws(); if self.b.get(self.i) == Some(&c) { self.i += 1; Ok(()) } else { Err(()) } }
    fn lit(&mut self, word: &str, v: Json) -> Result<Json, ()> {
        if self.b[self.i..].starts_with(word.as_bytes()) { self.i += word.len(); Ok(v) } else { Err(()) }
    }

    fn value(&mut self) -> Result<Json, ()> {
        self.ws();
        match self.b.get(self.i).ok_or(())? {
            b'n' => self.lit("null", Json::Null),
            b't' => self.lit("true", Json::Bool(true)),
            b'f' => self.lit("false", Json::Bool(false)),
            b'"' => Ok(Json::Str(self.string()?)),
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') { self.i += 1; return Ok(Json::Arr(items)) }
                loop {
                    items.push(self.value()?);
                    self.ws();
                    match self.b.get(self.i) { Some(b',') => self.i += 1, Some(b']') => { self.i += 1; return Ok(Json::Arr(items)) } _ => return Err(()) }
                }
            }
            b'{' => {
                self.i += 1;
                let mut fields = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') { self.i += 1; return Ok(Json::Obj(fields)) }
                loop {
                    self.ws();
                    let key = self.string()?;
                    self.eat(b':')?;
                    fields.push((key, self.value()?));
                    self.ws();
                    match self.b.get(self.i) { Some(b',') => self.i += 1, Some(b'}') => { self.i += 1; return Ok(Json::Obj(fields)) } _ => return Err(()) }
                }
            }
            _ => self.number(),
        }
    }

    fn number(&mut self) -> Result<Json, ()> {
        let start = self.i;
        while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') { self.i += 1 }
        core::str::from_utf8(&self.b[start..self.i]).ok().and_then(|t| t.parse::<f64>().ok()).map(Json::Num).ok_or(())
    }

    fn hex4(&mut self) -> Result<u32, ()> {
        let t = core::str::from_utf8(self.b.get(self.i..self.i + 4).ok_or(())?).map_err(|_| ())?;
        self.i += 4;
        u32::from_str_radix(t, 16).map_err(|_| ())
    }

    fn string(&mut self) -> Result<String, ()> {
        if self.b.get(self.i) != Some(&b'"') { return Err(()) }
        self.i += 1;
        let mut out = String::new();
        loop {
            let start = self.i;
            while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' { self.i += 1 }
            out.push_str(core::str::from_utf8(&self.b[start..self.i]).map_err(|_| ())?);
            match self.b.get(self.i).ok_or(())? {
                b'"' => { self.i += 1; return Ok(out) }
                _ => {
                    self.i += 1;
                    let e = *self.b.get(self.i).ok_or(())?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'), b'\\' => out.push('\\'), b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'), b'f' => out.push('\u{c}'), b'n' => out.push('\n'), b'r' => out.push('\r'), b't' => out.push('\t'),
                        b'u' => {
                            let mut code = self.hex4()?;
                            if (0xD800..0xDC00).contains(&code) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                self.i += 2;
                                let low = self.hex4()?;
                                code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                            }
                            out.push(char::from_u32(code).ok_or(())?);
                        }
                        _ => return Err(()),
                    }
                }
            }
        }
    }
}
