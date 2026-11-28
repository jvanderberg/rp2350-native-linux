//@ milestone: M3
//@ expect: accept
// An enum `Tok<'a>` holding slices of the source, matched; the slices
// outlive the tokens.
enum Tok<'a> {
    Word(&'a str),
    Num(i64),
    End,
}

fn classify(s: &str) -> Tok<'_> {
    let b = s.as_bytes();
    if b.len() == 0 {
        return Tok::End;
    }
    if b[0] >= b'0' && b[0] <= b'9' {
        let mut n = 0i64;
        for i in 0..b.len() {
            n = n * 10 + (b[i] - b'0') as i64;
        }
        Tok::Num(n)
    } else {
        Tok::Word(s)
    }
}

fn word_of<'a>(t: &Tok<'a>) -> &'a str {
    match t {
        Tok::Word(w) => w,
        Tok::Num(_) => "#",
        Tok::End => "",
    }
}

fn main() {
    let src = "abc";
    let w;
    {
        let t = classify(src);
        w = word_of(&t);
        match t {
            Tok::Word(x) => println!("word {}", x),
            Tok::Num(n) => println!("num {}", n),
            Tok::End => println!("end"),
        }
    }
    let t2 = classify("42");
    if let Tok::Num(n) = t2 {
        println!("{} {}", w, n);
    }
}
