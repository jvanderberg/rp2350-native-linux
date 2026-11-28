//@ milestone: M5
//@ expect: E0597
// A trait method's returned reference outlives its receiver, a local of
// the generic body.
trait Get {
    fn get(&self) -> &i32;
}

struct S {
    v: i32,
}

impl Get for S {
    fn get(&self) -> &i32 {
        &self.v
    }
}

fn f<T: Get>(t: T) -> i32 {
    let r;
    {
        let x = t;
        r = x.get();
    }
    *r
}

fn main() {
    println!("{}", f(S { v: 3 }));
}
