//@ milestone: M5
// A type with a derived PartialEq/PartialOrd (Rhs = Self) and a user
// `impl PartialEq<i32>`/`PartialOrd<i32>`: the argument's type selects the
// impl, a method call's (`s.eq(&t)`, `s.eq(&5)`) and an operator's (`s ==
// t`, `s == 0`, an unsuffixed integer taking the i32 impl). (Fuzz bug 12.)
use std::cmp::Ordering;
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct S {
    a: i32,
}
impl PartialEq<i32> for S {
    fn eq(&self, other: &i32) -> bool {
        self.a == *other
    }
}
impl PartialOrd<i32> for S {
    fn partial_cmp(&self, other: &i32) -> Option<Ordering> {
        self.a.partial_cmp(other)
    }
}
struct M(u8);
impl PartialEq<u8> for M {
    fn eq(&self, o: &u8) -> bool {
        self.0 == *o
    }
}
impl PartialEq<bool> for M {
    fn eq(&self, o: &bool) -> bool {
        (self.0 != 0) == *o
    }
}
fn main() {
    let s = S { a: 1 };
    let t = S { a: 2 };
    println!("{:?} {} {} {} {}", s.partial_cmp(&t), s.lt(&t), s.eq(&s), s == 0, s < 0);
    println!("{:?} {} {} {}", s.partial_cmp(&5), s.lt(&0), s.eq(&1), s.ne(&t));
    println!("{} {} {} {} {}", s == t, s != t, s < t, s >= 1, s > -1);
    let m = M(3);
    println!("{} {} {} {}", m == 3, m == true, m.eq(&4), m != false);
}
