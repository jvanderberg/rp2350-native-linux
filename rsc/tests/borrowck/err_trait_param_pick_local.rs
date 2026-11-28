//@ milestone: M5
//@ expect: E0515
// A trait method that ties its result to both arguments: returning it
// when one argument is a local is an error.
trait Pick {
    fn pick<'a>(&'a self, other: &'a i32) -> &'a i32;
}

struct S {
    v: i32,
}

impl Pick for S {
    fn pick<'a>(&'a self, other: &'a i32) -> &'a i32 {
        if self.v > *other { &self.v } else { other }
    }
}

fn f<T: Pick>(t: &T) -> &i32 {
    let k = 5;
    t.pick(&k)
}

fn main() {
    let s = S { v: 1 };
    println!("{}", f(&s));
}
