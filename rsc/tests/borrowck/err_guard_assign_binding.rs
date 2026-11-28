//@ milestone: M5
//@ expect: E0594
// A `mut` by-value binding can't be assigned in its arm's guard.
struct D(u32);
fn main() {
    let v = Some(D(1));
    match v {
        Some(mut d) if {
            d.0 = 2;
            true
        } =>
        {
            d.0 = 3;
        }
        _ => {}
    }
}
