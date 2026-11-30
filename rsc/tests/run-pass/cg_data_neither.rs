//@ milestone: M6
// F0: a program that uses no std data table (trim, contains, println):
// its object holds only its own data, not std's (the Unicode tables are
// in libstd.a's members).
fn main() {
    let s = "  hello, world  ".trim();
    println!("{} {}", s, s.contains("wor"));
}
