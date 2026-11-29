//@ milestone: M5
//@ expect: E0507
// A by-value binding is a reference in its arm's guard: moving it there.
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {}
}
fn eat(_d: D) -> bool {
    true
}
fn main() {
    let v = Some(D(1));
    match v {
        Some(d) if eat(d) => {}
        _ => {}
    }
}
