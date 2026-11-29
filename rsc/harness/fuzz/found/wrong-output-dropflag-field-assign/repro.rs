// After a field of a Drop value is assigned, a move on one branch makes
// the value undroppable on the other: rsc never drops it when c is false.
// rustc: "end f", "drop 5", "drop 5", "end f"; rsc: "end f", "drop 5", "end f".
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn f(c: bool) {
    let mut v = D(1);
    v.0 = 5;
    if c { drop(v); }
    println!("end f");
}
fn main() {
    f(false);
    f(true);
}
