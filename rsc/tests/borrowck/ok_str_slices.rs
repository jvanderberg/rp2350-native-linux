//@ milestone: M3
//@ expect: accept
// Slicing `&str`s and holding several slices.
fn split_at_space(s: &str) -> (&str, &str) {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] != b' ' {
        i += 1;
    }
    if i == b.len() { (s, "") } else { (&s[..i], &s[i + 1..]) }
}

fn main() {
    let text = "hello world";
    let (a, b) = split_at_space(text);
    let (c, d) = split_at_space(b);
    println!("[{}] [{}] [{}] [{}]", a, b, c, d);
}
