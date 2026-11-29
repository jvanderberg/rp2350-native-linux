enum E0 {
    V0 { x0: f32, x1: i32, x2: i32 },
    V1,
}
struct D0 {
}
const C1: E0 = E0::V0 { x0: 4294967296.0f32, x1: -1_237_694_573, x2: -225450737 };
fn f0(n: u32, mut a0: D0, a1: Option<D0>) {
    let v1: isize = (if (match C1 { E0::V1 => true, _ => false }) { { let b2: isize = -2147483647isize; b2 } } else { 32767 });
}
fn main() {
}
