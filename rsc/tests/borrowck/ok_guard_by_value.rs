//@ milestone: M5
//@ expect: accept
// By-value bindings move only once their arm's guard passes, so a failed
// guard leaves the scrutinee whole for the next arm.
struct D(u32);
impl Drop for D {
    fn drop(&mut self) {}
}
fn main() {
    let v = (D(1), D(2));
    match v {
        (a, b) if a.0 > b.0 => {
            let _x = a;
        }
        (a, _) => {
            let _y = a;
        }
    }
    let o = Some(D(3));
    match o {
        Some(d) if d.0 == 0 => drop(d),
        Some(d) if d.0 == 3 => drop(d),
        _ => {}
    }
}
