struct S0 {
    f0: (f64,),
    f1: isize,
}
struct S1 {
}
struct S3(i64, i32, char, Option<i16>, Result<usize, i32>);
struct H0 {
    g0: [u64; 6],
    g1: Vec<i64>,
    g2: Vec<isize>,
    g3: Box<i32>,
}
fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}
fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
fn on_ref<T, R, F: Fn(&T) -> R>(x: &T, f: F) -> R {
    f(x)
}
use std::cmp::Ordering;
struct ErrA(u32);
struct ErrB(u32);
impl From<ErrA> for ErrB {
    fn from(e: ErrA) -> ErrB {
        ErrB(e.0 ^ 1000)
    }
}
fn step(x: i32) -> Result<i32, ErrA> {
    if x % 3 == 0 { Err(ErrA(x as u32)) } else { Ok(x / 2 + 1) }
}
fn chain(x: i32) -> Result<i32, ErrB> {
    let a = step(x)?;
    let b = step(a)?;
    Ok(a ^ b)
}
fn conv_err(x: i32) -> u32 {
    match chain(x) {
        Ok(v) => v as u32,
        Err(ErrB(c)) => c,
    }
}
const C0: Result<bool, i32> = Ok(true);
const C1: u16 = 34;
static G2: [f32; 27] = [-24.969f32; 27];
impl S1 {
    const K3: u8 = 59;
}
impl S0 {
    fn f0(self, a0: &[Option<i32>], a1: (Option<i32>, Option<i32>), a2: &Option<i16>, a3: i32, a4: &mut u32, a5: Option<u32>) -> Option<S3> {
        let v10: String = "caf\u{e9}".to_string();
        let mut v11: i64 = (v10.len() as i64);
        let v22: H0 = H0 { g0: call1(|c12: [u64; 6]| [c12[(S1::K3 as usize) % 6], 0x998fcac171b5cffdu64, c12[(v11 as usize) % 6], (match (c12[(v11 as usize) % 6]).cmp(&{ let b19: u64 = c12[2]; b19 }) { Ordering::Less => call1(|c20: Option<i64>| 0x53u64, Some(v11)), Ordering::Equal => 35u64, Ordering::Greater => 71u64 }), c12[(C1 as usize) % 6], ('b21: { if (match S1::K3 { 123u8..126 => true, _ => false }) { break 'b21 c12[(C1 as usize) % 6]; } c12[(S1::K3 as usize) % 6] })], (match a1 { (_, None) => [63u64; 6], (Some(p13 @ -406_255_771..=35), Some(p14)) => [75u64, 9223372036854775808u64, 19u64, 0x0u64, 8930695857328753222u64, 6_498_354_022_729_204_855u64], (None, ..) => [50u64, 0x28u64, (v10.len() as u64), 10_783_023_538_343_822_312u64, 18446744073709551615u64, 4u64], (p15, None) => [call0(|| -> u64 { 31u64 }), (52u64).overflowing_add(0x4360c7c95e079720u64).0, 140737488355328u64, 10_892_030_199_460_588_610u64, (52u64).saturating_sub(0x7fffffffffffffff), 64u64], w16 => [(9u64).wrapping_add(0x21u64), (41u64).overflowing_mul(92u64).0, 10u64, 3_701_078_468_928_852_253u64, 19u64, 1u64] })), g1: Vec::new(), g2: vec![(conv_err(i32::MIN.rem_euclid(a3)) as isize)], g3: Box::new(-583241925i32) };
        Some(S3(4642496371758179371, a3, (if (G2 != G2) { '7'.to_ascii_lowercase() } else { '9' }), Some(-32767i16), Ok(2usize)))
    }
}
fn main() {
    let mut m1: [Option<i32>; 3] = [Some(-173455707i32); 3];
    let mut m2: Option<i16> = None;
    let mut m3: u32 = u32::from(true);
    let r16: Option<S3> = (S0 { f0: (6.2e-109f64,), f1: 49isize }).f0(&m1[1..3], (m1[(C1 as usize) % 3], Some(14747156i32)), &m2, ('b6: { if (m2 == Some(-21_561i16)) { break 'b6 0i32; } twice(|c7| (c7 >> (c7 & 31)), -20i32) }), &mut m3, (match S1::K3 { 0..86 => Some(39u32), p8 @ 0b1000011..=236u8 if (G2.partial_cmp(&[f32::NAN; 27]) != Some(Ordering::Greater)) => Some((match C0 { Err(i32::MIN..-777001941) => 4_082_663_928u32, Err(-332468959i32..=540_839_952) => 0x52b82426u32, Err(p12 @ -1677590620..=0) => 3_252_619_062u32, Err(1407574929) => 1_952_785_215u32, Ok(false) => 4294967294u32, _ => 2_962_496_167u32 })), 0x74 => Some(576_618_785u32), 0x7 => Some(on_ref(&m2, |c14: &Option<i16>| u32::MAX)), w11 => on_ref(&(None), |c15: &Option<u32>| -> Option<u32> { *c15 }) }));
}
