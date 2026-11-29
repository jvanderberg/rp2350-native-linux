// A place argument is read when the call happens, not when the argument
// is evaluated: a later argument that writes (or moves) the place changes
// it. rustc: 10, 15, 17; rsc: 50, 65, 77. Moving out in a later argument
// (`g(d.id, &H { d: d })`) makes rsc reject the program (E0382).
fn g(a: u32, b: u32) -> u32 {
    a * 10 + b
}
fn bump(x: &mut u32) -> u32 {
    *x += 5;
    0
}
fn main() {
    let mut x = 1;
    println!("{}", g(x, { x = 5; 0 }));
    let mut y = 1;
    println!("{}", g(y, bump(&mut y)));
    let mut p = (1u32, 2u32);
    println!("{}", g(p.0, { p.0 = 7; 0 }));
}
