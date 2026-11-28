//@ milestone: M5
//@ expect: E0502
// The textbook case (plan 5.2): a shared borrow of v is live at the push.
fn main() {
    let mut v = vec![1, 2, 3];
    let r = &v[0];
    v.push(4);
    println!("{}", r);
}
