//@ rank: 2
//@ item: RefCell borrow, borrow_mut
//@ src: Book 15.5
use std::cell::RefCell;
fn main() {
    let c = RefCell::new(vec![1, 2]);
    c.borrow_mut().push(3);
    {
        let r1 = c.borrow();
        let r2 = c.borrow();
        println!("{} {}", r1.len(), r2[0]);
    }
    *c.borrow_mut() = vec![9];
    println!("{:?} {:?}", c.borrow(), c);
    let v = c.into_inner();
    println!("{:?}", v);
}
