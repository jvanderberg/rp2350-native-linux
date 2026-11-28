//@ milestone: M3
//@ expect: accept
// A tokenizer struct over `&'a str` hands out `&'a str` words that stay
// usable after the tokenizer is gone.
struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Lexer<'a> {
        Lexer { src: src, pos: 0 }
    }

    fn next_word(&mut self) -> Option<&'a str> {
        let b = self.src.as_bytes();
        while self.pos < b.len() && b[self.pos] == b' ' {
            self.pos += 1;
        }
        if self.pos >= b.len() {
            return None;
        }
        let start = self.pos;
        while self.pos < b.len() && b[self.pos] != b' ' {
            self.pos += 1;
        }
        Some(&self.src[start..self.pos])
    }
}

fn first_two(s: &str) -> (&str, &str) {
    let mut lx = Lexer::new(s);
    let a = match lx.next_word() {
        Some(w) => w,
        None => "",
    };
    let b = match lx.next_word() {
        Some(w) => w,
        None => "",
    };
    (a, b)
}

fn main() {
    let text = "  hello big world";
    let (a, b) = first_two(text);
    println!("{} {}", a, b);
}
