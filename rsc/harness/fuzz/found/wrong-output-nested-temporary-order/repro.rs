// Drop order of nested temporaries: temporaries are dropped at the end of
// the statement in reverse order of creation, and H(1) is created (as f's
// argument, while H(2)'s field is evaluated) before H(2). rsc drops them in
// the opposite order, as if H(2)'s slot came first.
// rustc: "drop 2", "drop 1", "2"; rsc: "drop 1", "drop 2", "2".
struct H(u32);
impl Drop for H {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn f(a: &H) -> u32 {
    a.0
}
fn main() {
    let x = f(&H(f(&H(1)) + 1));
    println!("{}", x);
}
