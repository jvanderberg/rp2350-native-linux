// Drop order: a temporary in the tail expression of an `if`'s `else` block
// is dropped at the end of the block (the block is a temporary scope).
// rsc keeps it until the end of the enclosing statement. The `then` block
// and `match` arms are right.
// rustc: "drop 3", "made 4", "drop 4", "7"; rsc: "made 4", "drop 4", "drop 3", "7".
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn id(d: &D) -> u32 {
    d.0
}
fn mk(n: u32) -> D {
    println!("made {}", n);
    D(n)
}
fn g(c: bool) -> u32 {
    (if c { 0 } else { id(&D(3)) }) + id(&mk(4))
}
fn main() {
    println!("{}", g(false));
}
