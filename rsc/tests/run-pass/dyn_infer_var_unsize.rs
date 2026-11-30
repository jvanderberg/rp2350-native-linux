//@ milestone: M6
// G122 (fuzz found/rsc-crash-dyn-infer-var, min.rs): unsizing a generic
// ADT whose argument is still an inference variable (`Wr { v: 3i32 }`)
// to a dyn panicked in dyn_coerce.
trait Sh {
    fn a(&self) -> i64;
}

struct Wr<T> {
    v: T,
}

impl<T> Sh for Wr<T> {
    fn a(&self) -> i64 {
        7
    }
}

fn main() {
    let w = Wr { v: 3i32 };
    let d: &dyn Sh = &w;
    println!("{}", d.a());
}
