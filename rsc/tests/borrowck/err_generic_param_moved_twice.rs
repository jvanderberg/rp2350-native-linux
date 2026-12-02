//@ milestone: M5
//@ expect: E0382
// A `T` without `Copy` is moved: using it again is an error.
fn dup<T>(x: T) -> (T, T) {
    let a = x;
    let b = x;
    (a, b)
}

fn main() {
    let (a, b) = dup(3);
    println!("{} {}", a, b);
}
