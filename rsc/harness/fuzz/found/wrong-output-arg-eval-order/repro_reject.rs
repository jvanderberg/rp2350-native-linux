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
