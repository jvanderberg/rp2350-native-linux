//@ rank: 2
//@ item: fn apply<F: Fn(i32) -> i32>(f: F), impl Fn param
//@ src: Book 13.1
fn apply<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 {
    f(x)
}
fn apply_twice<F>(mut f: F) where F: FnMut() {
    f();
    f();
}
fn compose(f: impl Fn(i32) -> i32, g: impl Fn(i32) -> i32, x: i32) -> i32 {
    g(f(x))
}
fn main() {
    println!("{}", apply(|x| x * 10, 4));
    let mut n = 0;
    apply_twice(|| n += 5);
    println!("{n} {}", compose(|x| x + 1, |x| x * 2, 3));
}
