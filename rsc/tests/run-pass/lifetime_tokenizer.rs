//@ milestone: M3
// Structs and enums with lifetime parameters: a tokenizer over `&'a str`
// that hands out `Tok<'a>` borrowing the source, through `impl<'a>`
// methods, elided `Parser` and `Parser<'_>` in signatures, and a
// `Display` impl for `Tok<'_>`.
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok<'a> {
    Word(&'a str),
    Num(i64),
    Punct(u8),
}

impl<'a> fmt::Display for Tok<'a> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Tok::Word(w) => write!(f, "word '{}'", w),
            Tok::Num(n) => write!(f, "num {}", n),
            Tok::Punct(c) => write!(f, "punct {}", *c as char),
        }
    }
}

fn is_alpha(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || c == b'_'
}

fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Parser<'a> {
        Parser { src, pos: 0 }
    }

    fn peek_byte(&self) -> Option<u8> {
        let b = self.src.as_bytes();
        if self.pos < b.len() { Some(b[self.pos]) } else { None }
    }

    fn rest(&self) -> &str {
        &self.src[self.pos..]
    }

    fn next(&mut self) -> Option<Tok<'a>> {
        let b = self.src.as_bytes();
        while self.pos < b.len() && b[self.pos] == b' ' {
            self.pos += 1;
        }
        let c = self.peek_byte()?;
        let start = self.pos;
        if is_alpha(c) {
            while self.pos < b.len() && (is_alpha(b[self.pos]) || is_digit(b[self.pos])) {
                self.pos += 1;
            }
            Some(Tok::Word(&self.src[start..self.pos]))
        } else if is_digit(c) {
            let mut n: i64 = 0;
            while self.pos < b.len() && is_digit(b[self.pos]) {
                n = n * 10 + (b[self.pos] - b'0') as i64;
                self.pos += 1;
            }
            Some(Tok::Num(n))
        } else {
            self.pos += 1;
            Some(Tok::Punct(c))
        }
    }
}

fn first_word(p: Parser) -> Option<&str> {
    let mut p = p;
    while let Some(t) = p.next() {
        if let Tok::Word(w) = t {
            return Some(w);
        }
    }
    None
}

fn count_words(p: &mut Parser<'_>) -> usize {
    let mut n = 0;
    while let Some(t) = p.next() {
        if let Tok::Word(_) = t {
            n += 1;
        }
    }
    n
}

fn longest<'a>(toks: &[Tok<'a>]) -> Option<&'a str> {
    let mut best: Option<&'a str> = None;
    for i in 0..toks.len() {
        if let Tok::Word(w) = toks[i] {
            match best {
                Some(b) if b.len() >= w.len() => {}
                _ => best = Some(w),
            }
        }
    }
    best
}

fn main() {
    let text = "let x1 = 42 + foo(7, bar);";
    let mut p = Parser::new(text);
    let mut toks = [Tok::Num(0); 16];
    let mut n = 0;
    while let Some(t) = p.next() {
        println!("{}", t);
        toks[n] = t;
        n += 1;
    }
    println!("{} tokens, rest {:?}", n, p.rest());
    println!("{:?}", toks[2]);
    println!("{}", toks[3] == Tok::Num(42));
    println!("{:?}", longest(&toks[..n]));
    let mut q = Parser::new("  alpha beta 3 gamma");
    q.next();
    println!("rest {:?}", q.rest());
    println!("words {}", count_words(&mut q));
    println!("first {:?}", first_word(Parser::new("12 + ok")));
    println!("first {:?}", first_word(Parser::new("1 2 3")));
}
