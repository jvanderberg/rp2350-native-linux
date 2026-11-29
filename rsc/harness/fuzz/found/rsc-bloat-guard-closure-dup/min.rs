//@ max-text: 14418
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct S0([usize; 4], u64, [i32; 4]);
struct S1(f64, S0, f32, u32, Result<u8, &'static str>);
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for u32 {
    fn make(n: u32) -> u32 {
        n as u32
    }
}
fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
fn once1<A, R>(f: impl FnOnce(A) -> R, a: A) -> R {
    f(a)
}
const C0: [u64; 19] = [0x1u64; 19];
const C1: S0 = S0([3915952939usize, 83usize, 44usize, 64usize], 17569532985598771568, [1712689985i32, 517793876i32, 0x5i32, 7i32]);
const C2: [u32; 20] = [16u32; 20];
static G3: u64 = 13904636365011552940;
fn f0() -> Option<[i64; 6]> {
    let (mut v13,): (i32,) = (match G3 { 34..=0x3a if C1.cmp(&(if (C1 == C1) { S0(pick::<[usize; 4]>((G3 < G3), C1.0, C1.0), 536870911, ('b2: { if (73isize != 259144026) { break 'b2 C1.2; } C1.2 })) } else { pick(true, C1, C1) })).is_ne() => ('b9: { if (C2[(G3 as usize) % 20] <= C2[(G3 as usize) % 20]) { break 'b9 (match G3 { p10 @ 0xa773830322bce299..=18446744073709551614u64 => (C1.2[(G3 as usize) % 4],), 1u64..=71 => (13i32,), p11 @ 0b1001010111011010100011100000110101011010111001100011001010111100..=u64::MAX => (C1.2[0],), 18446744073709551614u64 => (C1.2[(G3 as usize) % 4],), w12 => (-1i32,) }); } (C1.2[(G3 as usize) % 4],) }), 0x0..0b1010100 if (C1.1 >= C0[6]) => ((!C1.2[2]),), 6476445961529242360 if (0x1di8 <= 1) => (-2_017_466_297i32,), p3 @ 3..=99 if ((82u16 % 127u16) == (match p3 { 13760845516745155993 => 81u16, p4 @ 0b1111111111..=288230376151711743 if (once1(move |c5: S1| C1.0[2], S1(24.57, S0([(std::cmp::min(usize::MAX, C1.0[0]) % 65_535usize), (match (<u32 as Make>::make(30899) % 1024u32) { 0 => C1.0[2], _ => C1.0[(G3 as usize) % 4] }), twice(|c6: usize| c6, C1.0[1]), 0x10usize], 79u64, C1.2), 3.78e21f32, C2[(p4 as usize) % 20], Err("a"))) == C1.0[(p3 as usize) % 4]) => 97u16, 33..67 => 97u16, 22 | 2_147_483_648 if (16isize < isize::from(false)) => 86u16, 6546355952919136610 => 23_093u16, w7 => 32_769u16 })) => ((match (((-549755813889i64 & 4_611_686_018_427_387_903) - (98i64 & 4611686018427387903)) % 0b1000000000000000000000000000000000i64) { 0 => C1.2[(G3 as usize) % 4], _ => -15i32 }),), w8 => (call0(move || C1.2[3]),) });
    None
}
fn main() {
}
