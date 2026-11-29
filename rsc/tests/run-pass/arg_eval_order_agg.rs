//@ milestone: M2
// Aggregate fields, method receivers and binary operands are evaluated in
// order too: an operand is read when it is reached.
#[derive(Clone, Copy)]
struct P {
    v: u32,
}

impl P {
    fn add(self, n: u32) -> u32 {
        self.v * 10 + n
    }
}

struct S {
    a: u32,
    b: u32,
}

fn main() {
    let mut x = 1u32;
    let t = (x, { x = 5; 0u32 });
    println!("{} {}", t.0, t.1);
    let s = S { a: x, b: { x = 6; 1 } };
    println!("{} {}", s.a, s.b);
    let s2 = S { b: { x += 1; x }, a: x };
    println!("{} {}", s2.a, s2.b);
    let arr = [x, { x = 9; 2 }];
    println!("{} {}", arr[0], arr[1]);
    let mut p = P { v: 3 };
    println!("{}", p.add({ p.v = 4; 1 }));
    let mut n = 2u32;
    println!("{}", n + { n = 10; 1 });
    println!("{} {}", p.v, n);
}
