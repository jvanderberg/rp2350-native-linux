//@ milestone: M3
//@ expect: accept
// A borrow taken on one branch only; the write after the join is fine because the borrow is dead.
fn main() {
    let mut x = 1;
    let c = x > 0;
    if c {
        let r = &x;
        println!("{}", r);
    }
    x = 2;
    println!("{}", x);
}
