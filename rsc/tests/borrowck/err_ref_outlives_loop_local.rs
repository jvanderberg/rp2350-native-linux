//@ milestone: M3
//@ expect: E0597
// A reference to a loop-body local used after the loop.
fn main() {
    let mut r = &0;
    for i in 0..3 {
        let x = i * 2;
        r = &x;
    }
    println!("{}", r);
}
