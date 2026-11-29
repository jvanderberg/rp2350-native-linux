// False reject (rsc/sema 1dcd5e8): a type with both `PartialEq`/`PartialOrd`
// (Rhs = Self, derived) and `impl PartialEq<i32>`/`PartialOrd<i32>`. rsc picks
// one impl without the argument's type: a method call with a `&S` argument
// takes the i32 impl (E0308 "expected `&_`, found `&S`"), an operator with an
// unsuffixed integer takes the Self impl (E0308 "expected `S`, found
// `{integer}`"). `s < t`, `s == t`, `s.eq(&5)`, `s.partial_cmp(&5)`, `s.lt(&3)`
// are fine. rustc prints "Some(Less) true true false false".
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
fn main() {
    let s = S { a: 1 };
    let t = S { a: 2 };
    println!("{:?} {} {} {} {}", s.partial_cmp(&t), s.lt(&t), s.eq(&s), s == 0, s < 0);
}
