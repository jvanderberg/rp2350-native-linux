//@ milestone: M3
//@ expect: E0509
// Moving a field out of a type that implements Drop.
struct In {
    v: i32,
}

struct G {
    i: In,
}

impl Drop for G {
    fn drop(&mut self) {
        println!("drop");
    }
}

fn main() {
    let g = G { i: In { v: 1 } };
    let i = g.i;
    println!("{}", i.v);
}
