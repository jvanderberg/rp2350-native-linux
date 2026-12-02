//@ milestone: M5
//@ expect: E0596
// M5 5b: `&mut *b` needs b to be mutable.

fn main() {
    let b = Box::new(5u32);
    let r = &mut *b;
    *r += 1;
}
