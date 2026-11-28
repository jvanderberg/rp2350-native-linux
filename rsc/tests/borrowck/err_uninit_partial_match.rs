//@ milestone: M3
//@ expect: E0381
// Uninitialized on one match arm.
fn main() {
    let x: i32;
    let k = 3;
    match k {
        1 => x = 10,
        2 => x = 20,
        _ => {}
    }
    println!("{}", x);
}
