//@ milestone: M6
//@ std-lite: oracle-only
// str's make_ascii_uppercase and make_ascii_lowercase, in place: on a
// &mut str, on a String through DerefMut, and on part of one.
fn main() {
    let mut s = String::from("Hello, Wörld ß!");
    s.make_ascii_uppercase();
    println!("{}", s);
    s.make_ascii_lowercase();
    println!("{}", s);
    let part: &mut str = &mut s[7..];
    part.make_ascii_uppercase();
    println!("{} {}", s, s.len());
    let mut t = String::from("mixed Case");
    let m: &mut str = t.as_mut_str();
    m.make_ascii_lowercase();
    println!("{}", t);
}
