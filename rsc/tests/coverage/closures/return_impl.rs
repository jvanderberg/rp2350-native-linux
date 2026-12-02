//@ rank: 3
//@ item: returning impl Fn(i32) -> i32
//@ src: Book 19.5
fn returns_closure() -> impl Fn(i32) -> i32 {
    |x| x + 1
}
fn counter() -> impl FnMut() -> u32 {
    let mut c = 0;
    move || { c += 1; c }
}
fn main() {
    let f = returns_closure();
    let mut c = counter();
    c();
    println!("{} {}", f(1), c());
}
