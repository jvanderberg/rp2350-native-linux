//@ milestone: M3
//@ expect: E0502
// A shared borrow from a method is alive at a `&mut self` call.
struct S {
    v: [i32; 2],
}

impl S {
    fn first(&self) -> &i32 {
        &self.v[0]
    }
    fn set(&mut self, x: i32) {
        self.v[0] = x;
    }
}

fn main() {
    let mut s = S { v: [1, 2] };
    let f = s.first();
    s.set(5);
    println!("{}", f);
}
