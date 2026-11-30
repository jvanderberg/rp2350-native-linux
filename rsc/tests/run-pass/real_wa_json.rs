//@ milestone: M6
// WORKAROUND COPY of tests/ports/json.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P4 = G41, P6 = G43, P12 = G50/G49, P15 = G52, P19 = G25, P27 = G64, P30 = G67, P32 = G69.
// Remove it when tests/ports/json.rs passes as written.
// json: a JSON tokenizer and parser over &str with a Peekable<CharIndices>,
// string escapes including \u, a Value enum with Index by key and by
// position, a compact and a pretty printer, and path queries like
// "servers[1].ports[0]". Errors carry the byte offset.
use std::collections::HashMap;
use std::fmt;
use std::ops::Index;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    // Keys in insertion order, plus an index for lookups.
    Obj(Vec<(String, Value)>, HashMap<String, usize>),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    Comma,
    Str(String),
    Num(f64),
    Lit(&'static str),
}

#[derive(Debug, PartialEq)]
struct JsonError {
    at: usize,
    msg: String,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "at byte {}: {}", self.at, self.msg)
    }
}

fn err<T>(at: usize, msg: impl Into<String>) -> Result<T, JsonError> {
    Err(JsonError { at, msg: msg.into() })
}

struct Lexer<'a> {
    src: &'a str,
    chars: Vec<(usize, char)>,
    at: usize,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Lexer { src, chars: src.char_indices().collect(), at: 0 }
    }

    fn next_c(&mut self) -> Option<(usize, char)> {
        let c = self.chars.get(self.at).copied();
        self.at += 1;
        c
    }

    fn string(&mut self, start: usize) -> Result<String, JsonError> {
        let mut s = String::new();
        loop {
            let (i, c) = match self.next_c() {
                Some(p) => p,
                None => return err(start, "unterminated string"),
            };
            match c {
                '"' => return Ok(s),
                '\\' => {
                    let (j, e) = self.next_c().ok_or(JsonError { at: i, msg: "bad escape".into() })?;
                    s.push(match e {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        'b' => '\u{8}',
                        'f' => '\u{c}',
                        '/' | '\\' | '"' => e,
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let (k, h) = self.next_c().ok_or(JsonError { at: j, msg: "short \\u".into() })?;
                                code = code * 16 + h.to_digit(16).ok_or(JsonError { at: k, msg: format!("bad hex {:?}", h) })?;
                            }
                            { let _ = code; '?' }
                        }
                        other => return err(j, format!("unknown escape \\{}", other)),
                    });
                }
                c if (c as u32) < 0x20 => return err(i, "control character in string"),
                c => s.push(c),
            }
        }
    }

    fn number(&mut self, start: usize) -> Result<f64, JsonError> {
        let mut end = start + 1;
        while let Some(&(i, c)) = self.chars.get(self.at) {
            if c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-') {
                end = i + 1;
                self.next_c();
            } else {
                break;
            }
        }
        let text = &self.src[start..end];
        parse_f64(text).or_else(|_| err(start, format!("bad number {:?}", text)))
    }

    fn tokens(mut self) -> Result<Vec<(usize, Tok)>, JsonError> {
        let mut out = Vec::new();
        while let Some((i, c)) = self.next_c() {
            let t = match c {
                ' ' | '\n' | '\t' | '\r' => continue,
                '{' => Tok::LBrace,
                '}' => Tok::RBrace,
                '[' => Tok::LBracket,
                ']' => Tok::RBracket,
                ':' => Tok::Colon,
                ',' => Tok::Comma,
                '"' => Tok::Str(self.string(i)?),
                '-' | '0'..='9' => Tok::Num(self.number(i)?),
                'a'..='z' => {
                    let mut word = String::new();
                    word.push(c);
                    while let Some(&(_, c)) = self.chars.get(self.at) {
                        if !c.is_ascii_lowercase() { break; }
                        word.push(c);
                        self.at += 1;
                    }
                    match word.as_str() {
                        "true" => Tok::Lit("true"),
                        "false" => Tok::Lit("false"),
                        "null" => Tok::Lit("null"),
                        _ => return err(i, format!("unknown word {:?}", word)),
                    }
                }
                other => return err(i, format!("unexpected {:?}", other)),
            };
            out.push((i, t));
        }
        Ok(out)
    }
}

struct Parser {
    toks: Vec<(usize, Tok)>,
    pos: usize,
    end: usize,
}

impl Parser {
    fn bump(&mut self) -> Result<(usize, Tok), JsonError> {
        let t = self.toks.get(self.pos).map(|t| t.clone());
        self.pos += 1;
        t.ok_or(JsonError { at: self.end, msg: "unexpected end".into() })
    }

    fn value(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth > 64 {
            return err(self.end, "too deep");
        }
        let (at, t) = self.bump()?;
        Ok(match t {
            Tok::Lit("true") => Value::Bool(true),
            Tok::Lit("false") => Value::Bool(false),
            Tok::Lit(_) => Value::Null,
            Tok::Num(n) => Value::Num(n),
            Tok::Str(s) => Value::Str(s),
            Tok::LBracket => {
                let mut items = Vec::new();
                if self.toks.get(self.pos).map(|t| &t.1) == Some(&Tok::RBracket) {
                    self.pos += 1;
                    return Ok(Value::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    match self.bump()? {
                        (_, Tok::Comma) => continue,
                        (_, Tok::RBracket) => break,
                        (at, t) => return err(at, format!("expected , or ] but found {:?}", t)),
                    }
                }
                Value::Arr(items)
            }
            Tok::LBrace => {
                let mut fields = Vec::new();
                let mut index = HashMap::new();
                if self.toks.get(self.pos).map(|t| &t.1) == Some(&Tok::RBrace) {
                    self.pos += 1;
                    return Ok(Value::Obj(fields, index));
                }
                loop {
                    let key = match self.bump()? {
                        (_, Tok::Str(k)) => k,
                        (at, t) => return err(at, format!("expected a key, found {:?}", t)),
                    };
                    match self.bump()? {
                        (_, Tok::Colon) => {}
                        (at, _) => return err(at, "expected :"),
                    }
                    let v = self.value(depth + 1)?;
                    match index.get(&key) {
                        Some(&i) => fields[i] = (key, v),
                        None => {
                            index.insert(key.clone(), fields.len());
                            fields.push((key, v));
                        }
                    }
                    match self.bump()? {
                        (_, Tok::Comma) => continue,
                        (_, Tok::RBrace) => break,
                        (at, t) => return err(at, format!("expected , or }} but found {:?}", t)),
                    }
                }
                Value::Obj(fields, index)
            }
            t => return err(at, format!("unexpected token {:?}", t)),
        })
    }
}

fn parse(src: &str) -> Result<Value, JsonError> {
    let toks = Lexer::new(src).tokens()?;
    let mut p = Parser { toks, pos: 0, end: src.len() };
    let v = p.value(0)?;
    if let Some((at, t)) = p.toks.get(p.pos) {
        return err(*at, format!("trailing {:?}", t));
    }
    Ok(v)
}

static NULL: Value = Value::Null;

impl Index<&str> for Value {
    type Output = Value;
    fn index(&self, key: &str) -> &Value {
        match self {
            Value::Obj(fields, index) => index.get(key).map(|&i| &fields[i].1).unwrap_or(&NULL),
            _ => &NULL,
        }
    }
}

impl Index<usize> for Value {
    type Output = Value;
    fn index(&self, i: usize) -> &Value {
        match self {
            Value::Arr(items) => items.get(i).unwrap_or(&NULL),
            _ => &NULL,
        }
    }
}

impl Value {
    fn query(&self, path: &str) -> &Value {
        let mut cur = self;
        for part in path.split('.') {
            let (name, rest) = part.split_once('[').unwrap_or((part, ""));
            if !name.is_empty() {
                cur = &cur[name];
            }
            for idx in rest.split('[').filter(|s| !s.is_empty()) {
                let n: usize = idx.strip_suffix(']').unwrap_or(idx).parse().unwrap_or(usize::MAX);
                cur = &cur[n];
            }
        }
        cur
    }

    fn write_pretty(&self, out: &mut String, indent: usize) {
        let pad = "  ".repeat(indent + 1);
        match self {
            Value::Arr(items) if !items.is_empty() => {
                out.push_str("[\n");
                for (i, v) in items.iter().enumerate() {
                    out.push_str(&pad);
                    v.write_pretty(out, indent + 1);
                    out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
                }
                out.push_str(&"  ".repeat(indent));
                out.push(']');
            }
            Value::Obj(fields, _) if !fields.is_empty() => {
                out.push_str("{\n");
                for (i, (k, v)) in fields.iter().enumerate() {
                    out.push_str(&format!("{}{:?}: ", pad, k));
                    v.write_pretty(out, indent + 1);
                    out.push_str(if i + 1 < fields.len() { ",\n" } else { "\n" });
                }
                out.push_str(&"  ".repeat(indent));
                out.push('}');
            }
            other => out.push_str(&other.to_string()),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Bool(b) => write!(f, "{}", b),
            Value::Num(n) if *n == (*n as i64) as f64 && n.abs() < 1e15 => write!(f, "{}", *n as i64),
            Value::Num(n) => write!(f, "{}", n),
            Value::Str(s) => {
                f.write_str("\"")?;
                for c in s.chars() {
                    match c {
                        '"' => f.write_str("\\\"")?,
                        '\\' => f.write_str("\\\\")?,
                        '\n' => f.write_str("\\n")?,
                        c if (c as u32) < 0x20 => write!(f, "\\u{:04x}", c as u32)?,
                        c => write!(f, "{}", c)?,
                    }
                }
                f.write_str("\"")
            }
            Value::Arr(items) => {
                write!(f, "[")?;
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "{}", v)?;
                }
                write!(f, "]")
            }
            Value::Obj(fields, _) => {
                write!(f, "{{")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "{}:{}", Value::Str(k.clone()), v)?;
                }
                write!(f, "}}")
            }
        }
    }
}

fn main() {
    let doc = r#"
    {
      "name": "cluster \"east\"",
      "version": 3,
      "ratio": -0.125e1,
      "enabled": true,
      "owner": null,
      "tags": ["a", "b\tc", "\u00e9t\u00e9"],
      "servers": [
        {"host": "alpha", "ports": [80, 443], "load": 0.75},
        {"host": "beta", "ports": [8080], "load": 1.5e-2},
        {"host": "gamma", "ports": [], "load": 0}
      ],
      "version": 4,
      "empty": {}
    }"#;
    let v = match parse(doc) {
        Ok(v) => v,
        Err(e) => {
            println!("parse error {}", e);
            return;
        }
    };
    println!("{}", v);
    let mut pretty = String::new();
    v.write_pretty(&mut pretty, 0);
    println!("{}", pretty);
    for q in ["name", "version", "servers[1].ports[0]", "servers[0].load", "tags[2]", "servers[2].ports", "nope.deeper[3]", "tags[9]"] {
        println!("{:<22} => {}", q, v.query(q));
    }
    if let Value::Arr(servers) = &v["servers"] {
        let total: f64 = servers.iter().filter_map(|s| if let Value::Num(n) = s["load"] { Some(n) } else { None }).sum();
        let hosts: Vec<String> = servers.iter().map(|s| s["host"].to_string()).collect();
        println!("hosts {:?}, total load {}", hosts, total);
    }
    let round = parse(&v.to_string()).map(|w| w == v);
    println!("round trip equal: {:?}", round);

    for bad in ["[1, 2", "{\"a\" 1}", "[1,]", "\"abc", "tru", "[\"\\x\"]", "{} {}", "-", "[\"\u{1}\"]", "", "{\"k\": [1, {\"z\": nul}]}"] {
        match parse(bad) {
            Ok(v) => println!("{:?} => ok {}", bad, v),
            Err(e) => println!("{:?} => {}", bad, e),
        }
    }
    let deep = "[".repeat(70) + &"]".repeat(70);
    println!("deep: {:?}", parse(&deep).err().map(|e| e.msg));
}
fn parse_f64(s: &str) -> Result<f64, ()> {
    let (mant, exp) = match s.bytes().position(|c| c == b'e' || c == b'E') { Some(i) => (&s[..i], Some(&s[i + 1..])), None => (s, None) };
    let (neg, m) = match mant.strip_prefix('-') { Some(r) => (true, r), None => (false, mant) };
    if m.is_empty() { return Err(()); }
    let mut v = 0.0f64; let mut scale = 0.0f64; let mut digits = 0;
    for c in m.chars() {
        if c == '.' { if scale != 0.0 { return Err(()); } scale = 1.0; continue; }
        let d = c.to_digit(10).ok_or(())? as f64;
        digits += 1;
        if scale == 0.0 { v = v * 10.0 + d; } else { scale /= 10.0; v += d * scale; }
    }
    if digits == 0 { return Err(()); }
    if let Some(e) = exp { let e: i32 = e.parse().map_err(|_| ())?; v *= 10f64.powi(e); }
    Ok(if neg { -v } else { v })
}
