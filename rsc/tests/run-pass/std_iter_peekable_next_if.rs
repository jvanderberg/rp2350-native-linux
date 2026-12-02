//@ milestone: M6
//@ std-lite: oracle-only
// G64: Peekable with one type parameter (a local and a fn of that
// type), next_if, next_if_eq, and iter::from_fn: a small tokenizer.
use std::iter::Peekable;
use std::str::Chars;

// (G113: the lexer's field `Peekable<Chars<'a>>`, a type whose own field
// is `Option<I::Item>`, with a lifetime argument.)
struct Lexer<'a> {
    it: Peekable<Chars<'a>>,
}

impl<'a> Lexer<'a> {
    fn number(&mut self) -> u32 {
        let mut n = 0;
        while let Some(c) = self.it.next_if(|c| c.is_ascii_digit()) {
            n = n * 10 + c.to_digit(10).unwrap();
        }
        n
    }
}

fn main() {
    let mut lx = Lexer { it: "12+345 +  6".chars().peekable() };
    let mut out = Vec::new();
    loop {
        while lx.it.next_if_eq(&' ').is_some() {}
        match lx.it.peek() {
            None => break,
            Some(&'+') => {
                lx.it.next();
                out.push(String::from("plus"));
            }
            Some(_) => out.push(lx.number().to_string()),
        }
    }
    println!("{:?}", out);
    let mut k = 0;
    let squares: Vec<u32> = std::iter::from_fn(|| {
        k += 1;
        if k <= 5 { Some(k * k) } else { None }
    })
    .collect();
    println!("{:?} {}", squares, k);
    let mut p = [1, 2, 3].iter().peekable();
    println!("{:?} {:?} {:?}", p.next_if(|x| **x > 1), p.next_if_eq(&&1), p.peek());
    let q = p.clone();
    println!("{:?} {:?}", p.collect::<Vec<_>>(), q.count());
}
