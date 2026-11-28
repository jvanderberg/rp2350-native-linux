//@ milestone: M3
//@ expect: accept
// Two structs borrowing two different locals mutably at once.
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
    let mut y = 10;
    let mut a = Counter { n: &mut x };
    let mut b = Counter { n: &mut y };
    a.bump();
    b.bump();
    a.bump();
    println!("{} {}", x, y);
}
