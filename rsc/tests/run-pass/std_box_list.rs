//@ milestone: M5
// A singly linked list of Option<Box<Node>>: push and pop at the front,
// in-place reversal, length, and the order its nodes drop in.

struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

impl Drop for Node {
    fn drop(&mut self) {
        println!("  drop node {}", self.val);
    }
}

struct List {
    head: Option<Box<Node>>,
    len: usize,
}

impl List {
    fn new() -> List {
        List { head: None, len: 0 }
    }

    fn push(&mut self, val: i32) {
        let next = self.head.take();
        self.head = Some(Box::new(Node { val, next }));
        self.len += 1;
    }

    fn pop(&mut self) -> Option<i32> {
        match self.head.take() {
            Some(mut n) => {
                self.head = n.next.take();
                self.len -= 1;
                Some(n.val)
            }
            None => None,
        }
    }

    fn peek(&self) -> Option<i32> {
        match &self.head {
            Some(n) => Some(n.val),
            None => None,
        }
    }

    fn reverse(&mut self) {
        let mut prev: Option<Box<Node>> = None;
        let mut cur = self.head.take();
        while let Some(mut n) = cur {
            cur = n.next.take();
            n.next = prev;
            prev = Some(n);
        }
        self.head = prev;
    }

    fn print(&self) {
        let mut cur = &self.head;
        print!("[");
        let mut first = true;
        while let Some(n) = cur {
            if !first {
                print!(" ");
            }
            print!("{}", n.val);
            first = false;
            cur = &n.next;
        }
        println!("] len {}", self.len);
    }

    fn sum(&self) -> i32 {
        sum_from(&self.head)
    }
}

fn sum_from(n: &Option<Box<Node>>) -> i32 {
    match n {
        Some(b) => b.val + sum_from(&b.next),
        None => 0,
    }
}

fn main() {
    let mut l = List::new();
    for i in 1..6 {
        l.push(i * 10);
    }
    l.print();
    println!("peek {:?} sum {}", l.peek(), l.sum());
    println!("pop {:?}", l.pop());
    l.print();
    l.reverse();
    l.print();
    if let Some(n) = l.head.as_mut() {
        n.val += 1;
    }
    l.print();
    println!("pop {:?}", l.pop());
    let mut e = List::new();
    println!("empty pop {:?} peek {:?} sum {}", e.pop(), e.peek(), e.sum());
    e.reverse();
    e.print();
    println!("drop the list");
    drop(l);
    println!("end");
}
