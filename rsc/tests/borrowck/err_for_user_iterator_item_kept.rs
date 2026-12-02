//@ milestone: M6
//@ expect: E0502
// A user iterator's `&'a T` items kept across a push to the Vec they
// borrow.

struct Each<'a> { v: &'a [i32], i: usize }

impl<'a> Iterator for Each<'a> {
    type Item = &'a i32;
    fn next(&mut self) -> Option<&'a i32> {
        let r = self.v.get(self.i);
        self.i += 1;
        r
    }
}

fn main() {
    let mut v = vec![1, 2, 3];
    let mut keep = Vec::new();
    for x in (Each { v: &v[..], i: 0 }) {
        keep.push(x);
    }
    v.push(4);
    println!("{}", keep.len());
}
