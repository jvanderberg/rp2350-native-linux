#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: bool,
    f1: i32,
    f2: i32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct S1 {
    f0: S0,
    f1: (u32, u32),
    f2: Result<u32, u8>,
    f3: i16,
    f4: u32,
}
struct S2 {
    f0: i32,
    f1: f64,
    f2: (u16, i32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum E1 {
    V0(i8, i32, f64),
    V2,
    V3,
}
fn add_i64(a: i64, b: i64) -> i64 {
    if (b > 0 && a > i64::MAX - b) || (b < 0 && a < i64::MIN - b) { a } else { a + b }
}
fn f0(mut a0: i16, a1: E1, a2: &[S1], a3: S0, a4: &f32, a5: &mut &'static str) -> i64 {
    let mut k2: u32 = 0;
    let v5: u32 = a2[(a0 as usize) % a2.len()].f4;
    (if ((if a2[(a0 as usize) % a2.len()].f0.f0 { v5 } else { a2[(v5 as usize) % a2.len()].f4 }) < k2) { 255i64 } else { add_i64(17_592_186_044_415i64, 9007199254740991i64) })
}
fn f2() -> Option<E1> {
    Some(E1::V2)
}
fn f4(a0: u64, mut a1: Option<f32>, a2: S0) -> bool {
    let mut k10: u32 = 0;
    (14i64 >= (match k10 { 10..=1_005_387_601 => 9223372036854775806i64, 3029013568 => 16777215i64, _ => -17i64 }))
}
impl S2 {
    fn f3(&mut self) -> [u32; 3] {
        let v5: u32 = 52;
        [v5; 3]
    }
    fn f6(self, a0: &S0) {
        let mut v3: i8 = 7;
        v3 = (if (35u16 <= ((self.f2.0 | 32768) - (self.f2.0 & 32767))) { (v3 ^ 91i8) } else { (if ('9' < '\u{10ffff}') { v3 } else { (-(v3 >> 1)) }) });
    }
}
fn main() {
    let mut m1: [S1; 2] = [S1 { f0: S0 { f0: true, f1: 865_688_422, f2: 7i32 }, f1: (3u32, 19u32), f2: Ok(0xb2b00cf9u32), f3: 16383, f4: 759_068_045 }; 2];
    let mut m2: f32 = -2.5e3f32;
    let mut m3: &'static str = "back\\slash";
    let r4: i64 = f0(m1[1].f3, E1::V3, &m1[1..=1], S0 { f0: m1[0].f0.f0, f1: m1[1].f0.f1, f2: m1[1].f0.f2 }, &m2, &mut m3);
    let mut m5: [S1; 5] = [m1[(r4 as usize) % 2], m1[(r4 as usize) % 2], S1 { f0: S0 { f0: m1[0].f0.f0, f1: m1[(r4 as usize) % 2].f0.f2, f2: m1[(r4 as usize) % 2].f0.f1 }, f1: m1[(r4 as usize) % 2].f1, f2: m1[(r4 as usize) % 2].f2, f3: 0b101111111000000, f4: m1[(r4 as usize) % 2].f4 }, m1[(r4 as usize) % 2], m1[(r4 as usize) % 2]];
    let mut m6: f32 = m2;
    let r8: i64 = f0(m5[(r4 as usize) % 5].f3, E1::V0(12i8, m5[(r4 as usize) % 5].f0.f2, -2.5e3), &m5[0..1], m1[1].f0, &m6, &mut m3);
    let mut v9: i16 = 127;
    let r14: Option<E1> = f2();
    let mut m15: S2 = S2 { f0: m1[(r4 as usize) % 2].f0.f2, f1: 3.917, f2: (9u16, m1[(r8 as usize) % 2].f0.f1) };
    let r16: [u32; 3] = m15.f3();
    let r18: bool = f4(14080603820959063529, Some(m2), m5[(v9 as usize) % 5].f0);
    let mut m19: S1 = S1 { f0: m5[(v9 as usize) % 5].f0, f1: m5[(r8 as usize) % 5].f1, f2: m5[4].f2, f3: m1[(r4 as usize) % 2].f3, f4: m5[(v9 as usize) % 5].f1.1 };
    let mut m21: S1 = S1 { f0: m1[(v9 as usize) % 2].f0, f1: m5[2].f1, f2: m5[(v9 as usize) % 5].f2, f3: v9, f4: 487_890_460 };
    let mut m23: S0 = S0 { f0: m19.f0.f0, f1: m19.f0.f1, f2: m1[(r8 as usize) % 2].f0.f2 };
    m15.f6(&m23);
}
