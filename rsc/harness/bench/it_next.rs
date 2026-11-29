// Iterator loops (M6 perf): summing through a local iterator's next(),
// which returns Option<&u32> (what for over v.iter() becomes).
fn make() -> Vec<u32> {
    let mut v = Vec::new();
    let mut i: u32 = 0;
    while i < 1000 {
        v.push(i * 7 % 13);
        i += 1;
    }
    v
}
struct It<'a> {
    v: &'a [u32],
    i: usize,
}
impl<'a> It<'a> {
    fn next(&mut self) -> Option<&'a u32> {
        if self.i < self.v.len() {
            let x = &self.v[self.i];
            self.i += 1;
            Some(x)
        } else {
            None
        }
    }
}
fn sum(v: &[u32]) -> u32 {
    let mut it = It { v: v, i: 0 };
    let mut s = 0;
    loop {
        match it.next() {
            Some(x) => s += *x,
            None => break,
        }
    }
    s
}
fn main() {
    let v = make();
    let mut total: u32 = 0;
    let mut r = 0;
    while r < 300 {
        total += sum(&v);
        r += 1;
    }
    println!("sum: {}", total);
}
