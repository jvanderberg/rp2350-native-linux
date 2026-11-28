//@ milestone: M3
//@ expect: E0499
// Two mutable borrows of the same field through methods.
struct S {
    v: i32,
}

impl S {
    fn get(&mut self) -> &mut i32 {
        &mut self.v
    }
}

fn main() {
    let mut s = S { v: 1 };
    let a = s.get();
    let b = s.get();
    *a += 1;
    *b += 1;
    println!("{}", s.v);
}
