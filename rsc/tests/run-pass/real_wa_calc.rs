//@ milestone: M6
// WORKAROUND COPY of tests/ports/calc.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P5 = G37, P7 = G38, P10 = G47, P12 = G50/G49, P15 = G52, P16 = G53.
// Remove it when tests/ports/calc.rs passes as written.
// calc: a calculator REPL over stdin. A tokenizer, a recursive-descent
// parser into an AST (Box'd enum), an evaluator with variables, functions
// and error reporting; `let x = ...`, `:vars` and `:quit` commands.
use std::collections::HashMap;
use std::fmt;
use std::io::{self, BufRead, Write};

fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
    Comma,
}

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Bin(Box<Expr>, char, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, PartialEq)]
enum CalcError {
    BadChar(char),
    Unexpected(Option<Token>),
    Unknown(String),
    Arity { name: String, want: usize, got: usize },
    DivZero,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use CalcError::*;
        match self {
            BadChar(c) => write!(f, "unexpected character {:?}", c),
            Unexpected(None) => write!(f, "unexpected end of input"),
            Unexpected(Some(t)) => write!(f, "unexpected token {:?}", t),
            Unknown(name) => write!(f, "unknown name `{}`", name),
            CalcError::Arity { name, want, got } => write!(f, "{}() takes {} argument(s), got {}", name, want, got),
            DivZero => f.write_str("division by zero"),
        }
    }
}

type Result<T> = std::result::Result<T, CalcError>;

fn tokenize(src: &str) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < bytes.len() && ((bytes[i] as char).is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let text = &src[start..i];
            out.push(Token::Num(parse_f64(text).map_err(|_| CalcError::BadChar('.'))?));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < bytes.len() && ((bytes[i] as char).is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Token::Ident(src[start..i].to_string()));
        } else {
            out.push(match c {
                '+' | '-' | '*' | '/' | '%' | '^' => Token::Op(c),
                '(' => Token::LParen,
                ')' => Token::RParen,
                ',' => Token::Comma,
                _ => return Err(CalcError::BadChar(c)),
            });
            i += 1;
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.toks.get(self.pos).map(|t| t.clone());
        self.pos += 1;
        t
    }

    fn expect(&mut self, want: Token) -> Result<()> {
        match self.next() {
            Some(t) if t == want => Ok(()),
            other => Err(CalcError::Unexpected(other)),
        }
    }

    // expr := term (('+'|'-') term)*
    fn expr(&mut self) -> Result<Expr> {
        let mut lhs = self.term()?;
        while let Some(&Token::Op(op)) = self.peek() {
            if op != '+' && op != '-' {
                break;
            }
            self.pos += 1;
            let rhs = self.term()?;
            lhs = Expr::Bin(Box::new(lhs), op, Box::new(rhs));
        }
        Ok(lhs)
    }

    // term := power (('*'|'/'|'%') power)*
    fn term(&mut self) -> Result<Expr> {
        let mut lhs = self.power()?;
        loop {
            match self.peek() {
                Some(Token::Op(op)) if "*/%".contains(*op) => {
                    let op = *op;
                    self.pos += 1;
                    let rhs = self.power()?;
                    lhs = Expr::Bin(Box::new(lhs), op, Box::new(rhs));
                }
                _ => return Ok(lhs),
            }
        }
    }

    // power := unary ('^' power)?     (right associative)
    fn power(&mut self) -> Result<Expr> {
        let base = self.unary()?;
        if self.peek() == Some(&Token::Op('^')) {
            self.pos += 1;
            let exp = self.power()?;
            return Ok(Expr::Bin(Box::new(base), '^', Box::new(exp)));
        }
        Ok(base)
    }

    fn unary(&mut self) -> Result<Expr> {
        if self.peek() == Some(&Token::Op('-')) {
            self.pos += 1;
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<Expr> {
        match self.next() {
            Some(Token::Num(n)) => Ok(Expr::Num(n)),
            Some(Token::Ident(name)) => {
                if self.peek() != Some(&Token::LParen) {
                    return Ok(Expr::Var(name));
                }
                self.pos += 1;
                let mut args = Vec::new();
                if self.peek() != Some(&Token::RParen) {
                    args.push(self.expr()?);
                    while self.peek() == Some(&Token::Comma) {
                        self.pos += 1;
                        args.push(self.expr()?);
                    }
                }
                self.expect(Token::RParen)?;
                Ok(Expr::Call(name, args))
            }
            Some(Token::LParen) => {
                let e = self.expr()?;
                self.expect(Token::RParen)?;
                Ok(e)
            }
            other => Err(CalcError::Unexpected(other)),
        }
    }
}

fn parse(src: &str) -> Result<Expr> {
    let mut p = Parser { toks: tokenize(src)?, pos: 0 };
    let e = p.expr()?;
    match p.next() {
        None => Ok(e),
        extra => Err(CalcError::Unexpected(extra)),
    }
}

struct Env {
    vars: HashMap<String, f64>,
}

impl Env {
    fn call(&self, name: &str, args: &[f64]) -> Result<f64> {
        let want = match name {
            "abs" | "floor" | "sq" => 1,
            "min" | "max" | "hyp2" => 2,
            "sum" => return Ok(args.iter().sum()),
            _ => return Err(CalcError::Unknown(name.to_string())),
        };
        if args.len() != want {
            return Err(CalcError::Arity { name: name.to_string(), want, got: args.len() });
        }
        Ok(match name {
            "abs" => args[0].abs(),
            "floor" => args[0].floor(),
            "sq" => args[0] * args[0],
            "min" => args[0].min(args[1]),
            "max" => args[0].max(args[1]),
            _ => args[0] * args[0] + args[1] * args[1],
        })
    }

    fn eval(&self, e: &Expr) -> Result<f64> {
        Ok(match e {
            Expr::Num(n) => *n,
            Expr::Var(v) => *self.vars.get(v).ok_or_else(|| CalcError::Unknown(v.clone()))?,
            Expr::Neg(inner) => -self.eval(inner)?,
            Expr::Bin(a, op, b) => {
                let (x, y) = (self.eval(a)?, self.eval(b)?);
                match op {
                    '+' => x + y,
                    '-' => x - y,
                    '*' => x * y,
                    '/' | '%' if y == 0.0 => return Err(CalcError::DivZero),
                    '/' => x / y,
                    '%' => x % y,
                    '^' => x.powi(y as i32),
                    _ => unreachable!("bad op {}", op),
                }
            }
            Expr::Call(name, args) => {
                let mut vals = Vec::new();
                for a in args { vals.push(self.eval(a)?); }
                self.call(name, &vals)?
            }
        })
    }
}

fn show(e: &Expr) -> String {
    match e {
        Expr::Num(n) => format!("{}", n),
        Expr::Var(v) => v.clone(),
        Expr::Neg(x) => format!("(-{})", show(x)),
        Expr::Bin(a, op, b) => format!("({} {} {})", show(a), op, show(b)),
        Expr::Call(f, args) => format!("{}({})", f, join(&args.iter().map(show).collect::<Vec<_>>(), ", ")),
    }
}

fn main() {
    let mut env = Env { vars: HashMap::new() };
    env.vars.insert("pi".to_string(), 3.141592653589793);
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut n = 0;
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        n += 1;
        write!(out, "[{}] ", n).unwrap();
        if line == ":quit" {
            writeln!(out, "bye").unwrap();
            break;
        }
        if line == ":vars" {
            let mut names: Vec<_> = env.vars.keys().cloned().collect();
            names.sort();
            for name in names {
                write!(out, "{}={} ", name, env.vars[&name]).unwrap();
            }
            writeln!(out).unwrap();
            continue;
        }
        let (target, src) = match line.strip_prefix("let ") {
            Some(rest) => match rest.split_once('=') {
                Some((name, src)) => (Some(name.trim().to_string()), src),
                None => {
                    writeln!(out, "error: let needs `=`").unwrap();
                    continue;
                }
            },
            None => (None, line),
        };
        let result = parse(src).and_then(|e| {
            let v = env.eval(&e)?;
            Ok((show(&e), v))
        });
        match (result, target) {
            (Ok((tree, v)), Some(name)) => {
                writeln!(out, "{} = {} = {}", name, tree, v).unwrap();
                env.vars.insert(name, v);
            }
            (Ok((tree, v)), None) => writeln!(out, "{} = {}", tree, v).unwrap(),
            (Err(e), _) => writeln!(out, "error: {}", e).unwrap(),
        }
    }
    out.flush().unwrap();
}
fn parse_f64(s: &str) -> std::result::Result<f64, ()> {
    let (neg, s) = match s.strip_prefix('-') { Some(r) => (true, r), None => (false, s) };
    if s.is_empty() { return Err(()); }
    let mut v = 0.0f64; let mut scale = 0.0f64; let mut digits = 0;
    for c in s.chars() {
        if c == '.' { if scale != 0.0 { return Err(()); } scale = 1.0; continue; }
        let d = c.to_digit(10).ok_or(())? as f64;
        digits += 1;
        if scale == 0.0 { v = v * 10.0 + d; } else { scale /= 10.0; v += d * scale; }
    }
    if digits == 0 { return Err(()); }
    Ok(if neg { -v } else { v })
}
