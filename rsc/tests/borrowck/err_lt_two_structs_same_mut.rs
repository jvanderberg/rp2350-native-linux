//@ milestone: M3
//@ expect: E0499
// Two structs holding `&mut` to the same local at once.
struct Counter<'a> {
    n: &'a mut i32,
}

impl<'a> Counter<'a> {
    fn bump(&mut self) {
        *self.n += 1;
    }
}

fn main() {
    let mut x = 0;
    let mut a = Counter { n: &mut x };
    let mut b = Counter { n: &mut x };
    a.bump();
    b.bump();
    println!("{}", x);
}
