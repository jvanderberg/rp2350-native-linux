//@ milestone: M5
// Vec of Drop values: what drops when, through pop, truncate, clear,
// reassignment, drop(), a struct holding a Vec, and Vec<Option<_>>.

struct Noisy {
    id: i32,
}

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("  drop {}", self.id);
    }
}

struct Bag {
    name: &'static str,
    items: Vec<Noisy>,
}

impl Drop for Bag {
    fn drop(&mut self) {
        println!("  drop bag {} ({} items)", self.name, self.items.len());
    }
}

fn fill(v: &mut Vec<Noisy>, from: i32, n: i32) {
    for i in 0..n {
        v.push(Noisy { id: from + i });
    }
}

fn main() {
    let mut v: Vec<Noisy> = Vec::new();
    fill(&mut v, 1, 5);
    println!("pop until empty");
    loop {
        match v.pop() {
            Some(n) => println!("got {}", n.id),
            None => break,
        }
    }
    println!("refill, truncate to 2, then clear");
    fill(&mut v, 10, 4);
    v.truncate(2);
    println!("len {}", v.len());
    v.clear();
    println!("len {} cap {}", v.len(), v.capacity() >= 4);
    println!("reassign");
    fill(&mut v, 20, 2);
    v = Vec::new();
    println!("after reassign {}", v.len());
    println!("explicit drop");
    fill(&mut v, 30, 3);
    drop(v);
    println!("a bag");
    {
        let mut b = Bag { name: "b", items: Vec::new() };
        fill(&mut b.items, 40, 3);
        let first = b.items.remove(0);
        println!("took {}", first.id);
    }
    println!("options");
    let mut o: Vec<Option<Noisy>> = Vec::new();
    o.push(Some(Noisy { id: 50 }));
    o.push(None);
    o.push(Some(Noisy { id: 52 }));
    let t = o[0].take();
    println!("took {} left {}", t.is_some(), o[0].is_none());
    o[2] = None;
    println!("set 2 to None");
    drop(t);
    let mut keep: Vec<Noisy> = Vec::new();
    fill(&mut keep, 60, 2);
    println!("end of main");
}
