//@ milestone: M3
//@ expect: reject
// Returning the wrong parameter under explicit lifetimes.
fn second<'a, 'b>(x: &'a i32, y: &'b i32) -> &'a i32 {
    if *x > 0 { x } else { y }
}

fn main() {
    let a = 1;
    let b = 2;
    println!("{}", second(&a, &b));
}
