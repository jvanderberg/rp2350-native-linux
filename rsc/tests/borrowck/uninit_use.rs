//@ milestone: M3
//@ expect: E0381
// Possibly uninitialized.
fn main() {
    let x: i32;
    let c = 3 > 2;
    if c {
        x = 1;
    }
    println!("{}", x);
}
