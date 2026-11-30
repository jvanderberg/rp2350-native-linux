//@ milestone: M6
// G124 (fuzz found/rsc-reject-dyn-fn-closure-infer): a closure in
// `Box::new(..)` or behind `&` at an expected `dyn Fn*(A) -> R` takes its
// parameter types from the dyn's signature, as from an `F: Fn(A) -> R`.
fn adder(k: i64) -> Box<dyn Fn(i64) -> i64> {
    Box::new(move |x| x.wrapping_add(k))
}
fn apply(f: &dyn Fn(u8) -> u32, v: u8) -> u32 {
    f(v)
}
fn main() {
    println!("{}", adder(3)(5));
    let f: Box<dyn Fn(i32) -> i32> = Box::new(|x| x + 1);
    let mut c = 0;
    let mut g: Box<dyn FnMut(u32) -> u32> = Box::new(move |d| {
        c += d.count_ones();
        c
    });
    let (a, b) = (g(7), g(1));
    println!("{} {} {} {}", f(41), apply(&|b| b.leading_zeros(), 3), a, b);
}
