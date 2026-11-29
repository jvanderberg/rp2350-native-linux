#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
enum E0 {
    #[default] V0,
}
struct D0 {
    id: u32,
    v: i32,
}
const C3: [i32; 6] = [1769369043i32, 2147483646i32, 0x43i32, -2128498762i32, -17i32, 1210356664i32];
fn f0(n: u32, a0: D0, a1: &[E0]) -> Result<i32, i32> {
    let v1: i16 = -11_174;
    let mut v4: Box<i32> = Box::new(C3[5]);
    let mut k6: u32 = 0;
    match &C3[..] {
        _ => {
                *v4 = ((!v1) as i32);
            let v65: Box<i32> = v4;
        }
        _ => {
        }
    }
    let v72: Result<i32, i32> = f0(n - 1, D0 { id: 2, v: 0b1110001011011110011010101011001i32 }, a1);
    (match k6 { 2745568604 => v72, _ => v72 })
}
fn main() {
}
