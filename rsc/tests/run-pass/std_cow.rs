//@ milestone: M6
//@ std-lite: oracle-only
// G144: Cow<str> and Cow<[T]> as hexdump (rsc/tests/ports) and ordinary
// code use them: a fn that sometimes allocates, matches! on the variant,
// to_mut, +=, From both ways, and ToOwned from the prelude.
use std::borrow::Cow;

fn ascii_column(block: &[u8]) -> Cow<'_, str> {
    if block.iter().all(|b| b.is_ascii_graphic() || *b == b' ') {
        Cow::Borrowed(std::str::from_utf8(block).unwrap())
    } else {
        Cow::Owned(block.iter().map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' }).collect())
    }
}

fn normalize(words: &[&str]) -> Vec<Cow<'static, str>> {
    let mut out = Vec::new();
    for w in ["alpha", "beta", "gamma"] {
        out.push(Cow::Borrowed(w));
    }
    for w in words {
        out.push(Cow::Owned(w.trim().to_owned()));
    }
    out
}

fn main() {
    for block in [&b"plain text"[..], b"tab\there", b"\x00\x01ok"] {
        let col = ascii_column(block);
        println!("{:?} {} borrowed: {}", col, col.len(), matches!(col, Cow::Borrowed(_)));
    }
    let mut c: Cow<str> = Cow::Borrowed("hello");
    c.to_mut().push_str(", world");
    println!("{} {}", c, matches!(c, Cow::Owned(_)));
    let mut s: Cow<str> = Cow::from("");
    s += "a";
    s += "b";
    println!("{} {}", s, s == "ab");
    let owned: String = String::from(s);
    println!("{} {}", owned, String::from('x'));
    let v: Cow<[i32]> = Cow::from(&[1, 2, 3][..]);
    let w: Vec<i32> = v.into_owned();
    println!("{:?}", w);
    let base = vec![4u8, 5];
    let mut b: Cow<[u8]> = Cow::from(&base);
    println!("{} {:?}", matches!(b, Cow::Borrowed(_)), b);
    b.to_mut().push(6);
    let back: Vec<u8> = Vec::from(b);
    let o: Cow<[u8]> = Cow::from(back.clone());
    println!("{:?} {} {}", back, matches!(o, Cow::Owned(_)), base.len());
    let n = normalize(&["  x ", "y"]);
    let joined: Vec<&str> = n.iter().map(|c| c.as_ref()).collect();
    println!("{}", joined.join(","));
    let t: String = "to_owned".to_owned();
    let u: i32 = 5.to_owned();
    println!("{} {}", t, u);
}
