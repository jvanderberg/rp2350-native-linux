//@ milestone: M5
// Tuple fields: a Copy field and a Drop value's field assigned, then the
// tuple (or one part) moved on a branch.
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn f(c: u32) {
    let mut t = (D(1), 2, D(3));
    t.1 = 4;
    t.0.0 = 5;
    let k = t.1;
    if c == 0 {
        drop(t);
    } else if c == 1 {
        drop(t.2);
    } else if c == 2 {
        t.2.0 = 6;
    }
    println!("end f {} {}", c, k);
}

fn g(c: bool) {
    let mut a = [D(7), D(8)];
    a[0].0 = 9;
    if c {
        drop(a);
    }
    println!("end g");
}

fn main() {
    f(0);
    f(1);
    f(2);
    f(3);
    g(false);
    g(true);
}
