//@ milestone: M5
// String through push_str, as_str and slicing (ASCII and multi-byte).

fn count_char(s: &str, c: u8) -> usize {
    let b = s.as_bytes();
    let mut n = 0;
    for i in 0..b.len() {
        if b[i] == c {
            n += 1;
        }
    }
    n
}

fn first_word(s: &str) -> &str {
    let b = s.as_bytes();
    for i in 0..b.len() {
        if b[i] == b' ' {
            return &s[..i];
        }
    }
    s
}

fn reversed_words(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut end = b.len();
    let mut i = b.len();
    while i > 0 {
        i -= 1;
        if b[i] == b' ' {
            if end > i + 1 {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(&s[i + 1..end]);
            }
            end = i;
        }
    }
    if end > 0 {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&s[..end]);
    }
    out
}

fn main() {
    let mut s = String::new();
    s.push_str("hello");
    s.push_str(", ");
    s.push_str("wörld");
    s.push('!');
    println!("{} {}", s.as_str(), s.len());
    println!("[{}] [{}] [{}]", &s[0..5], &s[7..], &s[..1]);
    let w = &s[7..13];
    println!("{} {}", w, w.len());
    println!("{}", first_word("alpha beta gamma"));
    println!("{}", first_word("single"));
    let r = reversed_words("the quick  brown fox");
    println!("[{}]", r.as_str());
    println!("{}", count_char(s.as_str(), b'l'));
    let mut line = String::with_capacity(4);
    for i in 0..5 {
        if i > 0 {
            line.push_str(", ");
        }
        line.push_str(&"abcdefgh"[i..i + 2]);
    }
    println!("{} {}", line.as_str(), line.len());
    let t = String::from(&line[4..9]);
    println!("{} {}", t.as_str(), t.as_str() == "bc, c");
    let mut euro = String::from("€");
    euro.push_str(&s[8..10]);
    println!("{} {}", euro.as_str(), euro.len());
    println!("{:?} {}", euro.pop(), euro.as_str());
    let e = String::new();
    println!("[{}] [{}]", &e[..], e.as_str());
}
