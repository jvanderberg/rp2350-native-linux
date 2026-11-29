// Iterator loops (M6 perf): it_next's loop through a trait with an
// associated Item and a generic fn.
fn make() -> Vec<u32> {
    let mut v = Vec::new();
    let mut i: u32 = 0;
    while i < 1000 {
        v.push(i * 7 % 13);
        i += 1;
    }
    v
}
trait Iter {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
}
struct It<'a> {
    v: &'a [u32],
    i: usize,
}
impl<'a> Iter for It<'a> {
    type Item = &'a u32;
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
fn total<'a, I: Iter<Item = &'a u32>>(mut it: I) -> u32 {
    let mut s = 0;
    loop {
        match it.next() {
            Some(x) => s += *x,
            None => break,
        }
    }
    s
}
fn sum(v: &[u32]) -> u32 {
    total(It { v: v, i: 0 })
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
