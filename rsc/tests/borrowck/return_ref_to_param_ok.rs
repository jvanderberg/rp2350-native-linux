//@ milestone: M3
//@ expect: accept
// Elision: the result borrows from the only reference parameter.
fn first(a: &[i32]) -> &i32 {
    &a[0]
}

fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

fn main() {
    let a = [7, 8];
    println!("{} {}", first(&a), longest("abc", "de"));
}
