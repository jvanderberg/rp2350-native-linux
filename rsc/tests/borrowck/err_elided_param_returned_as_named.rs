//@ milestone: M3
//@ expect: E0621
// A parameter with an elided lifetime returned as one with a named
// lifetime: the parameter's type needs the name.
fn pick<'a>(x: &i32, _y: &'a i32) -> &'a i32 {
    x
}

fn main() {
    let a = 1;
    let b = 2;
    println!("{}", pick(&a, &b));
}
