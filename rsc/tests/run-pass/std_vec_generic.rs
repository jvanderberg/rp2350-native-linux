//@ milestone: M5
// User generics and traits over std-lite: a generic stack, a trait bound
// through Vec<T>, Drop on a generic type.

trait Score {
    fn score(&self) -> i32;
}

struct Card {
    rank: i32,
}

impl Score for Card {
    fn score(&self) -> i32 {
        self.rank * 10
    }
}

impl Score for i32 {
    fn score(&self) -> i32 {
        *self
    }
}

struct Stack<T> {
    items: Vec<T>,
    name: &'static str,
}

impl<T> Stack<T> {
    fn new(name: &'static str) -> Stack<T> {
        Stack { items: Vec::new(), name }
    }
    fn push(&mut self, x: T) {
        self.items.push(x);
    }
    fn pop(&mut self) -> Option<T> {
        self.items.pop()
    }
    fn peek(&self) -> Option<&T> {
        self.items.last()
    }
    fn len(&self) -> usize {
        self.items.len()
    }
}

impl<T> Drop for Stack<T> {
    fn drop(&mut self) {
        println!("drop stack {} with {}", self.name, self.items.len());
    }
}

fn total<T: Score>(v: &Vec<T>) -> i32 {
    let mut t = 0;
    for i in 0..v.len() {
        t += v[i].score();
    }
    t
}

fn best<T: Score>(v: &Vec<T>) -> Option<usize> {
    let mut b: Option<usize> = None;
    for i in 0..v.len() {
        b = match b {
            Some(j) if v[j].score() >= v[i].score() => Some(j),
            _ => Some(i),
        };
    }
    b
}

fn fill<T: Copy>(x: T, n: usize) -> Vec<T> {
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(x);
    }
    v
}

fn main() {
    let mut s: Stack<i32> = Stack::new("ints");
    for i in 0..5 {
        s.push(i * 2);
    }
    println!("{:?} {:?} {}", s.pop(), s.peek(), s.len());
    let mut cards: Stack<Card> = Stack::new("cards");
    cards.push(Card { rank: 3 });
    cards.push(Card { rank: 12 });
    cards.push(Card { rank: 7 });
    println!("{} {:?}", total(&cards.items), best(&cards.items));
    println!("{} {:?}", total(&s.items), best(&s.items));
    let e: Vec<Card> = Vec::new();
    println!("{} {:?}", total(&e), best(&e));
    let f = fill(1.5f64, 3);
    println!("{} {} {}", f.len(), f[2], f.capacity());
    let g = fill('z', 0);
    println!("{} {}", g.len(), g.is_empty());
    let mut nested: Stack<Stack<u8>> = Stack::new("outer");
    nested.push(Stack::new("inner a"));
    nested.push(Stack::new("inner b"));
    if let Some(top) = nested.items.get_mut(0) {
        top.push(1);
    }
    let popped = nested.pop();
    println!("popped {}", popped.is_some());
    drop(popped);
    println!("end");
}
