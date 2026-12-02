//@ milestone: M5
//@ expect: E0594
// M5 5b: a Box's contents are as mutable as its binding.

struct P {
    n: u32,
}

fn main() {
    let b = Box::new(P { n: 1 });
    b.n = 2;
    let _ = b.n;
}
