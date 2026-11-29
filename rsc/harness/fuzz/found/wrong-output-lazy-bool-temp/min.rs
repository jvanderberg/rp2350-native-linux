#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct S0 {
    f0: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
struct S2 {
    f0: S0,
    f1: u32,
    f2: [bool; 3],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum K1 {
    #[default] V0 = -266,
}
struct D1 {
    id: u32,
    v: usize,
}
impl Drop for D1 {
    fn drop(&mut self) {
        println!("drop D1 {} {}", self.id, self.v);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    a: T,
    b: T,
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
impl Make for i32 {
    fn make(n: u32) -> i32 {
        n as i32
    }
}
fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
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
const C0: [i64; 23] = [-2i64; 23];
static G1: [u32; 16] = [2_989_609_379u32; 16];
const C2: Pair<u8> = Pair { a: 33u8, b: 67u8 };
impl S0 {
    const K3: i64 = -4;
}
fn f0(a0: &[Option<bool>], a1: &Option<D1>, mut a2: K1) -> [usize; 1] {
    [('b16: { if true { break 'b16 G1.len(); } 7usize })]
}
impl S2 {
    fn f1(self, a0: &mut Pair<S2>, a1: String, a2: S0, a3: Option<u8>) -> i32 {
        let mut v62: Option<D1> = Some(D1 { id: 1, v: 61 });
        68i32
    }
}
fn main() {
    let mut m1: [Option<bool>; 6] = [Some((pick::<isize>(matches!(S0::K3, 61..0x59i64), -852821989isize, 10isize) < 89)); 6];
    let mut m2: Option<D1> = Some(D1 { id: 6, v: (match S0::K3 { 38 => usize::from(false), -7_291_591_413_122_599_576 | -5315288589300756404 | 57 | 9_223_372_036_854_775_807i64 if same(&C2, &C2) => 118_326_361usize, -278603269001199085 | -5i64 | 4065695784304961509 => 2_381_609_643usize, w3 => (match (3_620_603_434usize).cmp(&3_092_639_237usize) { Ordering::Less => 0x4bf7165dusize, Ordering::Equal => 4_294_967_295usize, Ordering::Greater => 3_902_592_929usize }) }) });
    let r4: [usize; 1] = f0(&m1[0..6], &m2, K1::V0);
    let mut m5: Pair<S2> = Pair { a: S2 { f0: S0 { f0: (486505066 & 1073741823i32) }, f1: 2_991_652_050u32, f2: (if (m1 != [(match S0::K3 { p6 @ -456043972667602720..=8 => m1[(p6 as usize) % 6], 11 => Some(pick::<bool>((G1 != G1), false, pick::<bool>(((-7isize < 2097153) != (1_469_948_452u32 != 0x8)), false, (!(C0.cmp(&[first(&C0[..], (-(S0::K3 >> 1))); 23]) == Ordering::Greater))))), 6..43 => m1[(S0::K3 as usize) % 6], _ => m1[(S0::K3 as usize) % 6] }), (match S0::K3 { 10..=3941157595823146891 => m1[0], 24i64..=86 => m1[(S0::K3 as usize) % 6], 5_979_354_167_375_395_093i64 if S0::K3.partial_cmp(&S0::K3).is_none() => first(&m1[..], Some(matches!(S0::K3, -8_998_054_611_148_600_677 if matches!(S0::K3, -1140498443145691645..=-1115407593664217095 if (pick::<u32>((m1 >= [m1[5], None, m1[(S0::K3 as usize) % 6], None, first(&m1[..], pick(((1620557804u32 <= G1[11]) == (r4 == r4)), m1[4], Some((0x1a94cfeausize <= (r4[(S0::K3 as usize) % 1] % 0b100000000000usize))))), None]), ((G1[8] & 2147483647u32) + (first(&G1[..], G1[(S0::K3 as usize) % 16]) & 2147483647)), { let b8: u32 = G1[(S0::K3 as usize) % 16]; (b8 ^ (G1[(S0::K3 as usize) % 16] ^ G1[(S0::K3 as usize) % 16])) }) > first(&G1[..], G1[(S0::K3 as usize) % 16])))))), _ => m1[3] }), Some(true), m1[1], None, first(&m1[..], m1[(S0::K3 as usize) % 6])]) { ('b9: { if ((if true { 15u8 } else { C2.b }) != 240) { break 'b9 [(!((100.0f64 != pick(false, 60.176f64, -73.442f64)) | ((m1 <= m1) | S0::K3.cmp(&C0[3]).reverse().is_le()))); 3]; } [true; 3] }) } else { [true, true, true] }) }, b: pick::<S2>((match S0::K3 { -485513187289625691 => true, _ => false }), ('b10: { if (-68719476735i64 <= C0[17]) { break 'b10 S2 { f0: S0 { f0: 1101320044 }, f1: u32::default(), f2: [true, false, false] }; } S2 { f0: S0 { f0: (-633513075 & -1973997479) }, f1: 923171963, f2: (match S0::K3 { -17179869223..-17179869184 => [(!(88u8 == (conv_err(-170127955i32) as u8))); 3], _ => [((25u16 % 512u16) != 0); 3] }) } }), S2 { f0: S0 { f0: ('b11: { if (-1i16 == -11901i16) { break 'b11 pick(((r4[(S0::K3 as usize) % 1] << (r4[(S0::K3 as usize) % 1] & 31)) < r4[(S0::K3 as usize) % 1]), pick::<i32>((0x4eu32 <= G1[(S0::K3 as usize) % 16]), pick::<i32>(false, 966377162i32, -192245345i32), 92i32), i32::make(33383)); } -134_217_727i32 }) }, f1: G1[(S0::K3 as usize) % 16], f2: [(4u16 < pick(((0i64 <= S0::K3) ^ (true | false)), <u16 as From<u8>>::from(pick::<u8>(false, C2.b, C2.a)), (r4[(S0::K3 as usize) % 1] as u16))), (match S0::K3 { -9223372036854775807..=18i64 => true, _ => false }), ((S0::K3 <= S0::K3) != (0u16 != u16::from(true)))] }) };
    let r13: i32 = (S2 { f0: S0 { f0: i32::make(27576) }, f1: G1[(S0::K3 as usize) % 16], f2: [('\\' < 'a'); 3] }).f1(&mut m5, String::new(), S0 { f0: -976_539_568 }, Some(std::cmp::max(C2.a, ({ let b12: u8 = 100u8; (b12 ^ 87u8) } / (std::cmp::max(63u8, (C2.a % (C2.a | 1))) | 1)))));
    let r14: i32 = (S2 { f0: S0 { f0: r13 }, f1: (((G1[(r13 as usize) % 16] >> (first(&G1[..], pick(true, G1[(S0::K3 as usize) % 16], G1[(r13 as usize) % 16])) & 31)) & 2_147_483_647) + (G1[(r13 as usize) % 16] & 2147483647)), f2: [((r4 >= f0(&m1[4..6], &Some(D1 { id: 7, v: (((conv_err(86i32) as usize) & 13) / (r4[(r13 as usize) % 1] | 1)) }), K1::V0)) || (first(&r4[..], (r4[(S0::K3 as usize) % 1] | 1usize)) != 607_727_827)), false, true] }).f1(&mut m5, "a".to_string(), pick((match r13 { -2147483647i32 => true, _ => false }), S0 { f0: i32::default(), ..Default::default() }, S0 { f0: r13 }), None);
}
