//@ milestone: M3
//@ expect: accept
// A declared bound `'a: 'b` lets a longer reference be returned as the shorter one.
fn pick<'a: 'b, 'b>(x: &'a i32, _y: &'b i32) -> &'b i32 {
    x
}

fn main() {
    let a = 1;
    let b = 2;
    println!("{}", pick(&a, &b));
}
