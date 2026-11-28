//@ milestone: M3
//@ expect: reject
// "lifetime may not live long enough" has no error code.
fn pick<'a, 'b>(x: &'a i32, _y: &'b i32) -> &'b i32 {
    x
}

fn main() {
    let a = 1;
    let b = 2;
    println!("{}", pick(&a, &b));
}
