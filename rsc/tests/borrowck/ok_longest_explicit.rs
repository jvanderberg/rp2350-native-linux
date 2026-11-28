//@ milestone: M3
//@ expect: accept
// Explicit lifetimes: the result lives as long as both inputs.
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

fn main() {
    let a = "hello";
    let r;
    {
        let b = "hi";
        r = longest(a, b);
    }
    println!("{}", r);
}
