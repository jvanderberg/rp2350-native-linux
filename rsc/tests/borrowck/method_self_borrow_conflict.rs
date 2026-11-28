//@ milestone: M3
//@ expect: E0502
struct Buf {
    data: [u8; 4],
    len: usize,
}

impl Buf {
    fn first(&self) -> &u8 {
        &self.data[0]
    }
    fn clear(&mut self) {
        self.len = 0;
    }
}

fn main() {
    let mut b = Buf { data: [1, 2, 3, 4], len: 4 };
    let f = b.first();
    b.clear();
    println!("{} {}", f, b.len);
}
