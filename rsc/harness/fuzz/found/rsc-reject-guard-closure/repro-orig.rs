// The first reduction (seed 6110809), kept for the fragile shape: rsc says "lifetime may not live long enough" at the closure
// |c81: u8| v54 (line 31); rustc accepts. Fragile: dropping S0's other fields, the outer
// match on v41, the Result return type or the big u64 range bound makes it go away.
struct S0 {
    f0: [i8; 3],
    f1: Option<f64>,
    f2: Result<i32, &'static str>,
    f3: f64,
}
struct Pair<T> {
    a: T,
    b: T,
}
impl<T: Copy> Pair<T> {
    fn new(a: T, b: T) -> Self {
        Pair { a, b }
    }
}
fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C, a: A) -> C {
    g(f(a))
}

fn f6() -> Result<i32, u8> {
    let v41: u8 = 10;
    let v53: i16 = 0;
    let v54: Result<i32, &'static str> = Ok(95);
    {
        let mut a60: Pair<i16> = (match v41 { 0x6..=69 => Pair::new(0, compose(|c71: u64| S0 { f0: [0, 0, 0], f1: None, f2: (match c71 { 30..=2028401155089179115u64 if v54 != call1(|c81: u8| v54, 0) => v54, 50..=60 => call1(|c89: u8| v54, 0), _ => Err("a") }), f3: 0.0 }, |c72| v53, 7)), _ => Pair::new(6041i16, 0i16) });
    }
    Err(1)
}
fn main() {
    println!("{:?}", f6());
}
