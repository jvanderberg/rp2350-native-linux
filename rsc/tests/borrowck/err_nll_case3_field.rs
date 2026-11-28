//@ milestone: M3
//@ expect: E0506
// NLL problem case #3 through a field: a conditional early return of a borrow keeps it alive on the other path, so the write is E0506 (Polonius would accept).
struct Slot {
    val: Option<i32>,
    misses: u32,
}

impl Slot {
    fn get(&mut self) -> &mut i32 {
        if let Some(v) = &mut self.val {
            return v;
        }
        self.misses += 1;
        self.val = Some(0);
        match &mut self.val {
            Some(v) => v,
            None => panic!("empty"),
        }
    }
}

fn main() {
    let mut s = Slot { val: None, misses: 0 };
    *s.get() += 3;
    *s.get() += 4;
    println!("{:?} {}", s.val, s.misses);
}
