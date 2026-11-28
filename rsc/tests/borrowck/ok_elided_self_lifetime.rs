//@ milestone: M3
//@ expect: accept
// Elision ties the result to `&self`, not to the other argument.
struct Buf {
    data: [u8; 3],
}

impl Buf {
    fn at(&self, i: &usize) -> &u8 {
        &self.data[*i]
    }
}

fn main() {
    let b = Buf { data: [1, 2, 3] };
    let mut i = 1;
    let r = b.at(&i);
    i += 1;
    println!("{} {}", r, i);
}
