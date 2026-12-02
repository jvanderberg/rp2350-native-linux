//@ milestone: M3
//@ expect: accept
// A method returning `&mut` to a field, used then dropped.
struct S {
    a: i32,
    b: i32,
}

impl S {
    fn a_mut(&mut self) -> &mut i32 {
        &mut self.a
    }
    fn sum(&self) -> i32 {
        self.a + self.b
    }
}

fn main() {
    let mut s = S { a: 1, b: 2 };
    *s.a_mut() += 10;
    let r = s.a_mut();
    *r += 1;
    println!("{}", s.sum());
}
