// From tests/run-pass/big_tokenizer.rs: 3000 passes over a small source.
enum Kind {
    Ident,
    Number,
    Str,
    Punct,
    Keyword,
}

const MAX_TOKENS: usize = 128;

struct Tokens {
    kind: [u8; MAX_TOKENS],
    start: [usize; MAX_TOKENS],
    end: [usize; MAX_TOKENS],
    line: [u32; MAX_TOKENS],
}

fn kind_of(k: u8) -> Kind {
    match k {
        0 => Kind::Ident,
        1 => Kind::Number,
        2 => Kind::Str,
        3 => Kind::Punct,
        _ => Kind::Keyword,
    }
}

const KEYWORDS: [&str; 6] = ["fn", "let", "mut", "if", "else", "return"];
fn is_ident_start(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || c == b'_'
}

fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

fn is_keyword(s: &str) -> bool {
    for i in 0..KEYWORDS.len() {
        if KEYWORDS[i] == s {
            return true;
        }
    }
    false
}

fn kind_name(k: &Kind) -> &'static str {
    match k {
        Kind::Ident => "ident",
        Kind::Number => "number",
        Kind::Str => "string",
        Kind::Punct => "punct",
        Kind::Keyword => "keyword",
    }
}

fn tokenize(src: &str, out: &mut Tokens) -> Result<usize, (u32, u8)> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut n = 0;
    let mut line = 1;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c == b' ' || c == b'\t' {
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        let kind;
        if is_ident_start(c) {
            while i < b.len() && (is_ident_start(b[i]) || is_digit(b[i])) {
                i += 1;
            }
            kind = if is_keyword(&src[start..i]) { Kind::Keyword } else { Kind::Ident };
        } else if is_digit(c) {
            while i < b.len() && (is_digit(b[i]) || b[i] == b'_') {
                i += 1;
            }
            kind = Kind::Number;
        } else if c == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            if i >= b.len() {
                return Err((line, c));
            }
            i += 1;
            kind = Kind::Str;
        } else if c == b'=' || c == b'+' || c == b'-' || c == b'*' || c == b'(' || c == b')'
            || c == b'{' || c == b'}' || c == b';' || c == b'<' || c == b'>' || c == b','
        {
            i += 1;
            if i < b.len() && b[i] == b'=' && (c == b'=' || c == b'<' || c == b'>') {
                i += 1;
            }
            kind = Kind::Punct;
        } else {
            return Err((line, c));
        }
        if n == MAX_TOKENS {
            return Err((line, b'#'));
        }
        out.kind[n] = kind as u8;
        out.start[n] = start;
        out.end[n] = i;
        out.line[n] = line;
        n += 1;
    }
    Ok(n)
}

fn main() {
    let src = "fn main() {\n    let mut x = 42; // the answer\n    if x >= 10 { x = x - 1_000; }\n    say(\"hi \\\"there\\\"\", x);\n}\n";
    let mut t = Tokens { kind: [0; MAX_TOKENS], start: [0; MAX_TOKENS], end: [0; MAX_TOKENS], line: [0; MAX_TOKENS] };
    let mut total = 0;
    let mut h: usize = 0;
    let mut kw = 0;
    for _ in 0..3000 {
        match tokenize(src, &mut t) {
            Ok(n) => {
                total += n;
                for i in 0..n {
                    h = (h * 31 + t.end[i] - t.start[i] + t.kind[i] as usize) % 1000003;
                    if let Kind::Keyword = kind_of(t.kind[i]) {
                        kw += 1;
                    }
                }
            }
            Err(_) => h += 1,
        }
    }
    println!("tokenize: {} tokens, {} keywords, hash {}", total, kw, h);
}
