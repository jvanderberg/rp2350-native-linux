//@ milestone: M6
//@ std-lite: oracle-only
// borrow while a mutable borrow is alive: rustc's panic, at the caller's
// line.

use std::cell::RefCell;

fn main() {
    let r = RefCell::new(String::from("s"));
    let w = r.borrow_mut();
    println!("mutably borrowed {}", w.len());
    let x = r.borrow();
    println!("{}", x);
}
