//@ milestone: M2
//@ expect: accept
// An argument read before a later argument moves its base: d.id is copied
// when it is reached (fuzz: wrong-output-arg-eval-order, repro_reject.rs).
struct D {
    id: u32,
}
struct H {
    d: D,
}
fn g(a: u32, b: &H) -> u32 {
    a + b.d.id
}
fn f(d: D) -> u32 {
    g(d.id, &H { d: d })
}
fn main() {
    println!("{}", f(D { id: 4 }));
}
