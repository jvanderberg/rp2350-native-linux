//@ milestone: M6
//@ std-lite: oracle-only
// Rc and Weak: counts, clone, drop order (the value drops with the last
// Rc), ptr_eq, get_mut, try_unwrap, make_mut, downgrade and upgrade after
// the value is gone, and Rc<RefCell<..>> shared mutation.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

#[derive(Debug, Clone, PartialEq)]
struct Noisy {
    id: i32,
}

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.id);
    }
}

struct Node {
    val: i32,
    next: Option<Rc<RefCell<Node>>>,
}

fn main() {
    let a = Rc::new(Noisy { id: 1 });
    let b = Rc::clone(&a);
    println!("{} {} {:?} {}", Rc::strong_count(&a), Rc::weak_count(&a), b, Rc::ptr_eq(&a, &b));
    let w = Rc::downgrade(&a);
    println!("{} {} {:?}", Rc::strong_count(&a), Rc::weak_count(&a), match w.upgrade() { Some(r) => r.id, None => -1 });
    drop(a);
    println!("one left {}", w.strong_count());
    drop(b);
    println!("none left {} {:?}", w.strong_count(), w.upgrade().is_none());
    drop(w);

    let mut c = Rc::new(5);
    *Rc::get_mut(&mut c).unwrap() += 1;
    let c2 = c.clone();
    println!("{:?} {}", Rc::get_mut(&mut c), *c2);
    drop(c2);
    println!("{:?}", Rc::try_unwrap(c));
    let d = Rc::new(String::from("d"));
    let d2 = d.clone();
    let back = Rc::try_unwrap(d);
    println!("{:?} {}", back.is_err(), d2);

    let mut e = Rc::new(Noisy { id: 2 });
    let e2 = e.clone();
    Rc::make_mut(&mut e).id = 3;
    println!("{} {} {}", e.id, e2.id, Rc::strong_count(&e2));
    let mut f = Rc::new(Noisy { id: 4 });
    let fw = Rc::downgrade(&f);
    Rc::make_mut(&mut f).id = 5;
    println!("{} {:?}", f.id, fw.upgrade().is_none());
    drop(e);
    drop(e2);
    drop(f);
    println!("{} {:?} {:?}", Rc::new(7) == Rc::new(7), Rc::new(8), Weak::<i32>::new().upgrade().is_none());

    // a shared list
    let tail = Rc::new(RefCell::new(Node { val: 3, next: None }));
    let mid = Rc::new(RefCell::new(Node { val: 2, next: Some(tail.clone()) }));
    let head = Node { val: 1, next: Some(mid.clone()) };
    tail.borrow_mut().val = 30;
    let mut sum = head.val;
    let mut cur = head.next.clone();
    loop {
        match cur {
            Some(n) => {
                sum += n.borrow().val;
                cur = n.borrow().next.clone();
            }
            None => break,
        }
    }
    println!("{} {} {}", sum, Rc::strong_count(&tail), Rc::strong_count(&mid));
}
