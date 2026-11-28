//@ milestone: M3
//@ expect: E0381
// Possibly uninitialized: assigned only inside a loop that may not run.
fn main() {
    let x: i32;
    let n = 0;
    for i in 0..n {
        x = i;
        println!("{}", x);
        break;
    }
    println!("{}", x);
}
