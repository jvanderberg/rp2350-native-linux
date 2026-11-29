//@ milestone: M5
// Box<T>: deref, autoderef, drop, and a recursive list.

struct Noisy {
    id: i32,
}

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.id);
    }
}

struct Point {
    x: i32,
    y: i32,
}

impl Point {
    fn sum(&self) -> i32 {
        self.x + self.y
    }
    fn bump(&mut self) {
        self.x += 1;
    }
}

struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

fn sum_list(n: &Option<Box<Node>>) -> i32 {
    match n {
        Some(b) => b.val + sum_list(&b.next),
        None => 0,
    }
}

fn main() {
    let b = Box::new(5);
    println!("{}", *b + 1);
    let mut p = Box::new(Point { x: 1, y: 2 });
    p.bump();
    p.y = 10;
    println!("{} {} {}", p.x, p.y, p.sum());
    let r: &Point = &p;
    println!("{}", r.sum());
    let mut c = Box::new(0u64);
    *c += 7;
    println!("{}", *c);

    let mut list: Option<Box<Node>> = None;
    for i in 1..5 {
        list = Some(Box::new(Node { val: i, next: list.take() }));
    }
    println!("sum {}", sum_list(&list));

    let bb = Box::new(Box::new(Noisy { id: 1 }));
    println!("inner {}", bb.id);
    {
        let _n = Box::new(Noisy { id: 2 });
        println!("scope");
    }
    let raw = Box::into_raw(Box::new(Noisy { id: 3 }));
    println!("raw");
    let back = unsafe { Box::from_raw(raw) };
    println!("back {}", back.id);
    drop(back);
    let unit = Box::new(());
    let _ = unit;
    println!("end");
}
