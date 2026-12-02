//@ milestone: M5
//@ expect: accept
// A `T: Copy` parameter used twice is copied, not moved.
fn dup<T: Copy>(x: T) -> (T, T) {
    (x, x)
}

fn twice<T: Copy>(x: T, f: fn(T) -> i32) -> i32 {
    f(x) + f(x)
}

fn one(x: u8) -> i32 {
    x as i32
}

fn main() {
    let (a, b) = dup(3);
    println!("{} {}", a, b);
    println!("{}", twice(4u8, one));
}
