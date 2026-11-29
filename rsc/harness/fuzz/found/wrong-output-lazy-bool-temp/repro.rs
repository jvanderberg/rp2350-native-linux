struct D(u32);
impl Drop for D {
    fn drop(&mut self) { println!("drop {}", self.0); }
}
fn g(_: &D) -> bool { false }
fn h() -> bool { println!("h"); true }
fn main() {
    let x = g(&D(1)) || h();
    println!("x {}", x);
    let y = g(&D(2)) && h();
    println!("y {}", y);
    let z = (g(&D(3)) || true) && h();
    println!("z {}", z);
}
