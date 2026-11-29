//@ milestone: M5
// Drop order through Vec: the elements drop first to last when the Vec
// does, truncate drops the tail, pop/remove hand ownership back.

struct Noisy {
    id: i32,
}

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.id);
    }
}

fn make(n: i32) -> Vec<Noisy> {
    let mut v = Vec::new();
    for i in 0..n {
        v.push(Noisy { id: i });
    }
    v
}

fn main() {
    {
        let _v = make(3);
        println!("scope end");
    }
    let mut v = make(6);
    println!("truncate");
    v.truncate(4);
    println!("pop");
    let p = v.pop();
    println!("popped {}", p.as_ref().unwrap().id);
    drop(p);
    println!("remove");
    let r = v.remove(0);
    println!("removed {}", r.id);
    println!("insert");
    v.insert(1, Noisy { id: 10 });
    println!("overwrite");
    v[0] = Noisy { id: 20 };
    println!("clear");
    v.clear();
    println!("push after clear");
    v.push(Noisy { id: 30 });
    println!("drop r");
    drop(r);
    let mut boxes: Vec<Box<Noisy>> = Vec::new();
    boxes.push(Box::new(Noisy { id: 40 }));
    boxes.push(Box::new(Noisy { id: 41 }));
    let mut outer: Vec<Vec<Noisy>> = Vec::new();
    outer.push(make(2));
    outer.push(Vec::new());
    outer.push(make(1));
    let mut a = Noisy { id: 50 };
    let mut b = Noisy { id: 51 };
    std::mem::swap(&mut a, &mut b);
    println!("a {} b {}", a.id, b.id);
    let old = std::mem::replace(&mut a, Noisy { id: 52 });
    println!("old {}", old.id);
    println!("main end");
}
