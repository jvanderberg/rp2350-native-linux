//@ milestone: M6
//@ std-lite: oracle-only
// G55: str::escape_default, as Display, to_string and chars.
fn main() {
    let s = "tab\there \"quoted\" it's \\ new\nline é 🦀 \u{7f}\u{0}";
    println!("{}", s.escape_default());
    let t = s.escape_default().to_string();
    println!("{} {}", t.len(), t.capacity());
    let c: Vec<char> = "a\u{1F600}".escape_default().collect();
    println!("{:?} {:?}", c, "".escape_default().next());
    let mut it = "\n".escape_default();
    println!("{:?} {:?} {:?} {:?}", it.size_hint(), it.next(), it.size_hint(), it.next());
}
