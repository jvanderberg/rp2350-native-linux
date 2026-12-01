struct S0(Option<usize>, i64);
enum E0 {
    V0(u64, usize, isize),
    V3(u8, bool, u16),
}
enum K1 {
    V0 = -149,
    V2,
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
const C3: [u32; 34] = [1u32; 34];
impl S0 {
    const K4: f32 = 6.21e19;
}
fn mul_u64(a: u64, b: u64) -> u64 {
    if a < 4294967296 && b < 4294967296 { a * b } else { a ^ b }
}
fn f0() -> u32 {
    C3[18]
}
fn f2(mut a0: i64, a1: Option<K1>, a2: u16, a3: &[i64], a4: E0, mut a5: E0, a6: &'static str, mut a7: f64, a8: [usize; 6]) -> Option<Option<u64>> {
    if let E0::V3(_, p54, p55) = a5 {
    } else {
        let v83: K1 = a1?;
        println!("f2 it {:?}", (0x9u16..=16u16).min_by_key(|&x86| a8[(a2 as usize) % 6]));
    }
    None
}
fn main() {
    let r1: u32 = f0();
    let mut m2: [f32; 4] = [S0::K4, S0::K4, S0::K4, (1 as f32)];
    let mut m19: [i64; 4] = [('b20: { if (23u8 == 93) { break 'b20 8_315_967_014_274_766_992i64; } -9i64 }); 4];
    let r29: Option<Option<u64>> = f2(((79i64 & 4611686018427387903) + (((m19[(r1 as usize) % 4] & 0x7fffffff) * (((m19[(r1 as usize) % 4] & 2147483647) * (m19[(r1 as usize) % 4] & 2147483647)) & 2147483647)) & 4611686018427387903)), None, 24u16, &m19[2..4], E0::V3(212, ('b22: { if ((-((m19[(r1 as usize) % 4] >> (97isize & 63)) >> 1)) > -8916286771294019428) { break 'b22 call1(|c23| -> bool { (match c23 { 34 => true, _ => false }) }, 1_778_594_411isize); } ('b24: { if (42u8 <= 0x0) { break 'b24 (C3[(r1 as usize) % 34] > ((C3[(r1 as usize) % 34] & 2147483647) + (r1 & 0b1111111111111111111111111111111))); } false }) }), 36u16), E0::V0(mul_u64(7_221_366_724_436_466_093u64, 48u64), twice(|c25| 108_298_153usize, m2.len()), twice(|c26| c26, (!912_541_466isize))), "hello", (-1.643 - 5.87e194), [0b1100010usize, 2_872_062_835usize, (0x1usize / 256usize), ('b27: { if (r1 == C3[(r1 as usize) % 34]) { break 'b27 (1096274520usize ^ ((44usize & 2147483647) + (0b1000110111011000110001001110usize & 2147483647))); } (1u64 as usize) }), ('b28: { if (!((-127i8 % 8i8) == 0)) { break 'b28 57usize; } (58usize % 3usize) }), 16usize]);
}
