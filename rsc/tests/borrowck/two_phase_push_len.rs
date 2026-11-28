//@ milestone: M5
//@ expect: accept
// Two-phase borrows: v.len() runs before the &mut v of push is activated.
fn main() {
    let mut v = vec![1, 2, 3];
    v.push(v.len());
    println!("{}", v.len());
}
