//@ milestone: M5
// A field of a Drop value assigned on one branch, the value moved on
// another, or both in turn in a loop.
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn take(d: D) {
    println!("take {}", d.0);
}

fn f(c: u32) {
    let mut v = D(1);
    if c == 0 {
        v.0 = 5;
    } else if c == 1 {
        take(v);
    }
    println!("end f {}", c);
}

fn g(n: u32) {
    let mut v = D(10);
    let mut i = 0;
    while i < n {
        v.0 = v.0 + 1;
        if i == 2 {
            take(v);
            v = D(20);
        }
        i += 1;
    }
    println!("end g {}", n);
}

fn h(c: bool) {
    let mut v = D(30);
    if c {
        take(v);
        v = D(31);
    }
    v.0 = 32;
    println!("end h");
}

fn main() {
    f(0);
    f(1);
    f(2);
    g(2);
    g(5);
    h(false);
    h(true);
}
