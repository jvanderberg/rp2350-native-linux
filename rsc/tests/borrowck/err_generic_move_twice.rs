//@ milestone: M5
//@ expect: E0382
// A `T` without `Copy` is moved: using it twice in one tuple is a use
// after move.
fn dup<T>(x: T) -> (T, T) {
    (x, x)
}

fn main() {
    let p = dup(1);
    println!("{}", p.0);
}
