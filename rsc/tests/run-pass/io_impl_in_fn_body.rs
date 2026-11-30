//@ milestone: M6
// G98: an `impl` inside a fn body: inherent methods, a trait impl
// (Display, a user trait, an operator), generic, and one in a nested block.
use std::fmt;
use std::ops::Add;
trait Area { fn area(&self) -> u32; }
fn main() {
    struct X;
    impl X { fn f(&self) -> i32 { 1 } fn new() -> X { X } }
    println!("{} {}", X.f(), X::new().f());

    #[derive(Clone, Copy)]
    struct P { x: i32, y: i32 }
    impl Add for P { type Output = P; fn add(self, o: P) -> P { P { x: self.x + o.x, y: self.y + o.y } } }
    impl fmt::Display for P {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "({}, {})", self.x, self.y) }
    }
    let p = P { x: 1, y: 2 } + P { x: 10, y: 20 };
    println!("{}", p);

    struct R(u32, u32);
    impl Area for R { fn area(&self) -> u32 { self.0 * self.1 } }
    let shapes: Vec<R> = vec![R(2, 3), R(4, 5)];
    println!("{}", shapes.iter().map(|r| r.area()).sum::<u32>());

    struct W<T>(T);
    impl<T: Copy + Add<Output = T>> W<T> { fn twice(&self) -> T { self.0 + self.0 } }
    println!("{} {}", W(21).twice(), W(1.5f64).twice());
    {
        struct Inner;
        impl Inner { fn name(&self) -> &'static str { "inner" } }
        println!("{}", Inner.name());
    }
    println!("{} {}", helper(), helper2());
}
fn helper() -> u8 {
    struct H(u8);
    impl H { fn get(self) -> u8 { self.0 } }
    H(9).get()
}
fn helper2() -> u8 {
    struct H(u8);
    impl H { fn get(self) -> u8 { self.0 + 1 } }
    H(9).get()
}
