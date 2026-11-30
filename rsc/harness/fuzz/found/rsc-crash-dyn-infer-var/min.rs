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
