//@ milestone: M3
//@ expect: E0384
// An immutable binding assigned on a path where it was already assigned.
fn main() {
    let x: i32;
    let c = 2 > 1;
    x = 1;
    if c {
        x = 2;
    }
    println!("{}", x);
}
