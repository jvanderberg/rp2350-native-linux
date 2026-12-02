//@ milestone: M3
//@ expect: accept
// Calling a `&mut self` method on an array element in a loop.
struct C {
    n: i32,
}

impl C {
    fn inc(&mut self, k: i32) {
        self.n += k;
    }
}

fn main() {
    let mut cs = [C { n: 0 }, C { n: 10 }];
    for i in 0..2 {
        cs[i].inc(i as i32 + 1);
        cs[i].inc(cs[i].n);
    }
    println!("{} {}", cs[0].n, cs[1].n);
}
