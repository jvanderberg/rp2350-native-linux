//@ milestone: M6
// F0: ASCII-only char and str methods: none of std's Unicode tables in
// the program's object.
fn main() {
    let s = "Hello, World 42";
    let up = s.to_ascii_uppercase();
    let n = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let d = s.bytes().filter(|b| b.is_ascii_digit()).count();
    println!("{} {} {}", up, n, d);
}
