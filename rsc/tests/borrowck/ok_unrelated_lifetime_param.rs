//@ milestone: M3
//@ expect: accept
// The result borrows only from the first argument, so the second can be mutated afterwards.
fn first<'a, 'b>(x: &'a i32, _y: &'b i32) -> &'a i32 {
    x
}

fn main() {
    let a = 1;
    let mut b = 2;
    let r = first(&a, &b);
    b += 1;
    println!("{} {}", r, b);
}
