// Bug 10, simplest form: a call statement whose result needs dropping and
// whose argument is a temporary. The result is created after H(1), so it is
// dropped first. rustc: "drop D 2", "drop H 1", "end"; rsc: "drop H 1", "drop D 2", "end".
// (rsc seems to order a statement's temporaries by slot, outermost first.)
struct H(u32);
impl Drop for H {
    fn drop(&mut self) {
        println!("drop H {}", self.0);
    }
}
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop D {}", self.0);
    }
}
fn g(a: &H) -> D {
    D(a.0 + 1)
}
fn main() {
    g(&H(1));
    println!("end");
}
