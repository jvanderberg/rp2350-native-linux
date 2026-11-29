//@ rank: 2
//@ item: Rc<RefCell<T>> shared mutable state
//@ src: Book 15.5
use std::cell::RefCell;
use std::rc::Rc;
#[derive(Debug)]
struct Account { balance: i32 }
fn main() {
    let shared = Rc::new(RefCell::new(Account { balance: 10 }));
    let a = Rc::clone(&shared);
    let b = Rc::clone(&shared);
    a.borrow_mut().balance += 5;
    b.borrow_mut().balance *= 2;
    println!("{} {}", shared.borrow().balance, Rc::strong_count(&shared));
    let log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let l2 = log.clone();
    let add = move |s: &str| l2.borrow_mut().push(s.to_string());
    add("x");
    add("y");
    println!("{:?}", log.borrow());
}
