//@ rank: 4
//@ item: Cow<str> returned from a fn that sometimes allocates
//@ src: std
use std::borrow::Cow;
fn normalize(s: &str) -> Cow<str> {
    if s.contains(' ') {
        Cow::Owned(s.replace(' ', "_"))
    } else {
        Cow::Borrowed(s)
    }
}
fn main() {
    for s in ["a b", "ab"] {
        let n = normalize(s);
        let kind = match &n { Cow::Borrowed(_) => "borrowed", Cow::Owned(_) => "owned" };
        println!("{n} {kind} {}", n.len());
    }
    let owned: String = normalize("x y").into_owned();
    println!("{owned}");
}
