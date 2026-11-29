struct S0(isize);
enum E0 {
    V0(u32),
    V1(u8),
}
struct D0 {
    id: u32,
    v: u16,
}
struct H0 {
    g0: u64,
    g1: Option<D0>,
    g2: [u32; 5],
    g3: Option<D0>,
}
impl Drop for H0 {
    fn drop(&mut self) {
        println!("drop H0 {}", self.g0);
    }
}
const C0: [i32; 8] = [-989960604i32; 8];
const C1: i32 = 28i32;
impl S0 {
    const K2: u64 = 8_607_345_629_038_476_255;
}
fn f1(mut a0: Result<Option<i64>, &'static str>, mut a1: S0, a2: &[i32], a3: &H0, a4: isize, a5: Option<(i64, u64)>) -> Option<D0> {
    if (a2[(C1 as usize) % a2.len()] >= C0[6]) { None } else { Some(D0 { id: 8, v: { let b6: u16 = 2u16; b6 } }) }
}
fn main() {
    let mut m1: E0 = E0::V1(29);
    let mut m5: [i32; 1] = [C0[(S0::K2 as usize) % 8]; 1];
    let mut m6: H0 = H0 { g0: S0::K2, g1: f1(Ok(Some(-5_572_565_747_254_188_757i64)), S0(80isize), &C0[1..2], &H0 { g0: 15546759638273166633, g1: Some(D0 { id: 36, v: ((43 & 127) * (64 & 127)) }), g2: (match C1 { p7 => [391444565u32, 39u32, 82u32, 2433786964u32, 8u32] }), g3: Some(D0 { id: 37, v: 0xd6fa }) }, 2048, Some((4_269_077_881_646_192_956i64, S0::K2))), g2: [21u32, 2212568939u32, 1234872768u32, u32::MAX, 1067494148u32], g3: f1(Ok(Some(1336788019918159435i64)), S0(-2147483648), &C0, &H0 { g0: 2_199_023_255_551, g1: f1(Err("\u{1F600}!"), (if true { S0(70) } else { S0(-491895072) }), &m5, &H0 { g0: S0::K2, g1: Some(D0 { id: 38, v: (match m1 { E0::V0(p8) => 18u16, E0::V1(..) => 1u16 }) }), g2: [894225654u32, 0u32, 34u32, 69u32, 69u32], g3: f1(Ok(Some(-7i64)), S0(1_465_061_571isize), &m5[0..1], &H0 { g0: 43, g1: f1(Err("x y z"), S0(1_083_544_637), &m5[0..1], &H0 { g0: S0::K2, g1: Some(D0 { id: 39, v: 29 }), g2: [0x20001u32; 5], g3: Some(D0 { id: 40, v: 71 }) }, 1_040_856_627, None), g2: [4_294_967_295u32; 5], g3: Some(D0 { id: 41, v: 5 }) }, (62isize >> (m5[0] & 31)), Some((10i64, S0::K2))) }, (1897604783 | 27411918), (if false { None } else { None })), g2: [93u32; 5], g3: Some(D0 { id: 42, v: 43129u16 }) }, -1_864_316_478, Some((536870912i64, S0::K2))) };
}
