//@ milestone: M5
//@ expect: accept
//@ known: E: a place argument (`w[0]`, through Index::index's reference) is passed as `copy (*_7)` at the call, keeping the shared loan live at push's activation; rustc copies it to a temp first (as_operand)
// Fuzz bug 15: `w[0]` borrows `w` for Index::index during push's two-phase
// reservation; the i32 is copied out before push activates its `&mut`.

fn main() {
    let mut w: Vec<i32> = Vec::new();
    w.push(5);
    w.push(w[0]);
    w.push(w.len() as i32);
    let s = w[0] + w[1] + w[2];
    assert!(s == 15);
}
