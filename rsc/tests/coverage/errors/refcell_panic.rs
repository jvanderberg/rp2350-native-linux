//@ rank: 4
//@ item: RefCell double borrow_mut panic
//@ src: Book 15.5
use std::cell::RefCell;
fn main() {
    let c = RefCell::new(vec![1]);
    let a = c.borrow_mut();
    println!("{:?}", a);
    let b = c.borrow_mut();
    println!("{:?}", b);
}
