//@ milestone: M6
// G76 tier 1: `Vec<T> == [U; N]` and `Vec<T> == &[U; N]` (alloc's
// `__impl_slice_eq1`): `assert_eq!(v, [..])`, `!=`, a length mismatch,
// T != U (`Vec<String> == ["x"]` through String: PartialEq<&str>), the
// call order and short-circuit of the element `==`, and NaN.
use std::cell::Cell;

struct L<'a>(i32, &'a Cell<u32>);

impl<'a> PartialEq<i32> for L<'a> {
    fn eq(&self, o: &i32) -> bool {
        self.1.set(self.1.get() * 10 + self.0 as u32);
        self.0 == *o
    }
}

impl<'a> std::fmt::Debug for L<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "L({})", self.0)
    }
}

fn main() {
    let v = vec![1, 2, 3];
    assert_eq!(vec![1, 2], [1, 2]);
    assert_eq!(v, &[1, 2, 3]);
    assert_ne!(v, [1, 2, 4]);
    println!("{} {} {}", v == [1, 2, 3], v != [1, 2], v == [1, 2, 3, 4]);
    println!("{} {}", v == &[1, 2, 3], v != &[3, 2, 1]);
    let e: Vec<u8> = Vec::new();
    println!("{} {}", e == [0u8; 0], e == &[0u8; 0]);
    let s: Vec<String> = vec![String::from("x"), String::from("yz")];
    println!("{} {} {}", s == ["x", "yz"], s == ["x", "y"], s == &["x", "yz"]);
    let c = Cell::new(0);
    let w = vec![L(1, &c), L(2, &c), L(3, &c)];
    println!("{} {}", w == [1, 9, 3], c.get());
    c.set(0);
    println!("{} {}", w != [1, 2, 3], c.get());
    c.set(0);
    println!("{} {}", w == [1, 2], c.get());
    let f = vec![1.0, f64::NAN];
    println!("{} {}", f == [1.0, f64::NAN], f != [1.0, f64::NAN]);
    let n = vec![vec![1], vec![]];
    println!("{}", n == [vec![1], vec![]]);
}
