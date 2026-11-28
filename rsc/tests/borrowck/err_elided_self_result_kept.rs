//@ milestone: M3
//@ expect: E0506
// The elided result borrows `self`, so mutating `self` while it is alive fails.
struct Buf {
    data: [i32; 3],
}

impl Buf {
    fn at(&self, i: usize) -> &i32 {
        &self.data[i]
    }
}

fn main() {
    let mut b = Buf { data: [1, 2, 3] };
    let r = b.at(1);
    b.data[1] = 5;
    println!("{}", r);
}
