//@ milestone: M3
//@ expect: E0506
// Assigning in a loop while a borrow from before the loop is used after it.
fn main() {
    let mut x = 0;
    let r = &x;
    for i in 0..3 {
        x = i;
    }
    println!("{} {}", r, x);
}
