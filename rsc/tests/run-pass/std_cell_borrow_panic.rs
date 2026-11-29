//@ milestone: M6
//@ std-lite: oracle-only
// borrow_mut while a shared borrow is alive: rustc's panic, at the
// caller's line.

use std::cell::RefCell;

fn main() {
    let r = RefCell::new(0);
    let a = r.borrow();
    println!("borrowed {}", *a);
    let mut b = r.borrow_mut();
    *b += 1;
}
