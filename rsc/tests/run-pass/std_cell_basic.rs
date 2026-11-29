//@ milestone: M6
//@ std-lite: oracle-only
// Cell and RefCell: get/set/replace/take/swap, shared and mutable
// borrows, try_borrow while borrowed, Debug (also while mutably
// borrowed), and interior mutability through a shared reference.

use std::cell::{Cell, RefCell};

struct Counter {
    hits: Cell<u32>,
    log: RefCell<Vec<String>>,
}

impl Counter {
    fn hit(&self, what: &str) {
        self.hits.set(self.hits.get() + 1);
        self.log.borrow_mut().push(String::from(what));
    }
}

fn main() {
    let c = Cell::new(5);
    println!("{} {} {}", c.get(), c.replace(7), c.get());
    c.set(9);
    let d = Cell::new(1);
    c.swap(&d);
    println!("{} {} {:?} {}", c.get(), d.get(), c, c == d);
    let s = Cell::new(String::from("x"));
    println!("{:?} {:?}", s.take(), s.into_inner());
    let mut m = Cell::new(3);
    *m.get_mut() += 1;
    println!("{}", m.get());

    let k = Counter { hits: Cell::new(0), log: RefCell::new(Vec::new()) };
    k.hit("a");
    k.hit("b");
    println!("{} {:?}", k.hits.get(), k.log.borrow());

    let r = RefCell::new(vec![1, 2, 3]);
    {
        let a = r.borrow();
        let b = r.borrow();
        println!("{} {} {:?}", a.len(), b[0], r.try_borrow_mut().is_err());
        println!("{:?}", r);
    }
    {
        let mut w = r.borrow_mut();
        w.push(4);
        println!("{:?} {:?}", r, r.try_borrow().is_err());
        match r.try_borrow() {
            Ok(_) => println!("ok"),
            Err(e) => println!("{} / {:?}", e, e),
        }
        match r.try_borrow_mut() {
            Ok(_) => println!("ok"),
            Err(e) => println!("{} / {:?}", e, e),
        }
    }
    println!("{:?}", r.replace(vec![9]));
    println!("{:?} {:?}", r.take(), r);
    let r2 = RefCell::new(String::from("hi"));
    let r3 = r2.clone();
    r3.borrow_mut().push('!');
    println!("{} {} {}", r2.borrow(), r3.borrow(), r2 == r3);
    let mut r4 = RefCell::new(1);
    *r4.get_mut() += 1;
    println!("{}", r4.into_inner());
    let cc = RefCell::new(Cell::new(2));
    println!("{:?}", cc);
}
