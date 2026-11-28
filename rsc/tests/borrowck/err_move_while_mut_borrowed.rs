//@ milestone: M3
//@ expect: E0505
// Moving out while a mutable borrow is alive.
struct T {
    id: u32,
}

fn eat(t: T) -> u32 {
    t.id
}

fn main() {
    let mut t = T { id: 1 };
    let m = &mut t;
    let n = eat(t);
    m.id += n;
    println!("{}", n);
}
