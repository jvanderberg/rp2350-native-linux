//@ max-text: 6270
struct S1(f64);
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn first<T: Copy>(xs: &[T], d: T) -> T {
    if xs.is_empty() { d } else { xs[0] }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for u32 {
    fn make(n: u32) -> u32 {
        n as u32
    }
}
const C1: [f32; 27] = [478355.1f32; 27];
impl S1 {
    const K3: i8 = 0x1;
}
fn main() {
    fn l10(x0: isize) -> u32 {
        262144u32 ^ pick::<u32>((0b0u8 < 1), pick((52i64 != 55), 2214851614u32, 718695108u32), 0b11111100100101110110111010010101u32) ^ 3574993889u32 ^ 268435455u32 ^ (match S1::K3 { -33i8 => 257u32, -1 => (match x0 { 1_313_114_015isize => 72u32, _ if (C1 >= [pick::<f32>((87u32 <= 0b10010110111010110010000111011100), first(&C1[..], C1[18]), C1[22]); 27]) => 62u32, p12 @ 70..=0x4e => 1073741825u32, -52..-15 => 50u32, 6 | 14isize | 67 | 2_147_483_646 => 4294967294u32, _ => 2049u32 }), -17i8 | -14 | -1 | 0x52 => 1u32, -45..2 => 1u32, -10i8..1 => 1176041869u32, w11 => 0b1u32 }) ^ <u32 as Make>::make(37737) ^ 491293214u32
    }
}
