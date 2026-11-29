struct S0(Pair<f32>, i32, (char, f64, bool));
enum E0 {
    V0,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum K0 {
    V0 = -92,
    V3,
    V5,
}
struct D0 {
    id: u32,
    v: u32,
}
impl Drop for D0 {
    fn drop(&mut self) {
        println!("drop D0 {} {}", self.id, self.v);
    }
}
struct D1 {
    id: u32,
    v: u32,
}
struct D2 {
    id: u32,
}
struct H0 {
    g0: u8,
    g1: Result<i16, u8>,
    g2: Option<D2>,
    g3: Option<D1>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair<T> {
    a: T,
    b: T,
}
impl<T: Copy> Pair<T> {
    fn new(a: T, b: T) -> Self {
        Pair { a, b }
    }
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn first<T: Copy>(xs: &[T], d: T) -> T {
    if xs.is_empty() { d } else { xs[0] }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for isize {
    fn make(n: u32) -> isize {
        n as isize
    }
}
impl Make for u64 {
    fn make(n: u32) -> u64 {
        n as u64
    }
}
const C0: (i64, f64, u32) = (-8_579_484_618_773_259_289i64, 3.63e79f64, 64u32);
const C1: [u64; 22] = [12u64; 22];
fn f1(a0: &D1, a1: i32, a2: &H0, a3: D1, a4: E0, a5: &[bool], mut a6: [i32; 3], a7: K0, mut a8: Pair<Pair<u16>>) -> Option<Pair<i32>> {
    let v3: isize = -750268842;
    Some(Pair { a: a6[(v3 as usize) % 3], b: a6[(a1 as usize) % 3] })
}
fn f5(mut a0: D0, a1: D0, a2: bool, mut a3: f32, a4: &Pair<i64>, a5: &mut [K0], a6: &isize, a7: u32, a8: [Option<i64>; 1]) -> E0 {
        a0.id = { let b19: u32 = (128u8 as u32); b19 };
    match first(&C1[..], u64::make(a7)) {
        0x5 => {
            let mut v22: D0 = a0;
        }
        _ => {}
    }
    E0::V0
}
fn main() {
    let mut m1: D0 = D0 { id: 52, v: (if false { C0.2 } else { 29u32 }) };
    let mut m4: H0 = H0 { g0: 0b11111110, g1: Ok(19i16), g2: None, g3: Some(D1 { id: 54, v: m1.id }) };
    let mut m5: [bool; 3] = [false, false, false];
    let mut m11: [bool; 1] = [m5[0]; 1];
    let r12: Option<Pair<i32>> = f1(&D1 { id: 60, v: pick::<u32>(m11[0], 54u32, 57u32) }, 12, &m4, D1 { id: 59, v: m1.v }, E0::V0, &m5, [0x12i32; 3], pick::<K0>(false, K0::V5, K0::V3), (if false { Pair::new(Pair { a: 0x13u16, b: 18647u16 }, Pair { a: 22u16, b: 36u16 }) } else { Pair::new(Pair::new(57877u16, 76u16), Pair::new(13u16, 17u16)) }));
    let mut v13: usize = (match r12 { Some(p14) => 4138654902usize, Some(Pair { a: p15, b: 29 }) => 54usize, Some(Pair { a: -90_992_000..=2147483646, b: _ }) if (!m11[0]) => { let b17: usize = 61usize; b17 }, Some(_) => 3693237005usize, w16 => 0usize });
    let mut m18: S0 = S0(Pair::new(-39.742f32, 8.8e-15f32), 0b110011001000011010101010110001, (' ', C0.1, true));
    let mut m19: [K0; 1] = [K0::V0; 1];
    let mut m21: S0 = S0(m18.0, m18.1, m18.2);
    let mut m22: [K0; 4] = [m19[v13 % 1]; 4];
    let mut m24: Pair<i64> = Pair { a: C0.0, b: C0.0 };
    let mut m25: [K0; 2] = [m22[v13 % 4], m22[0]];
    let mut m26: isize = isize::make(65694);
    let r27: E0 = f5(D0 { id: 61, v: C0.2 }, D0 { id: 62, v: m1.v }, m21.2.2, m18.0.a, &m24, &mut m25[1..2], &m26, 92, [Some(9223372036854775806i64); 1]);
}
