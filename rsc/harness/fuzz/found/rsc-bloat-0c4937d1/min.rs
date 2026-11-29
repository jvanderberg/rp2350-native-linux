//@ max-text: 4740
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
const C0: (f64,) = (4.82e-86f64,);
const C1: Option<usize> = None;
fn f1() -> u64 {
    let v3: ([i32; 4], i32) = pick::<([i32; 4], i32)>((3i8 == 0), ([0x45da6e29i32; 4], -1340483238i32), ([0b1000101i32, 2_147_483_646i32, -139_550_153i32, 868_686_008i32], i32::MAX));
    let v6: [i8; 583] = pick((-8171519356969702835i64 > 256), [-58i8; 583], pick((v3.1 < v3.0[2]), (match C0 { (p7,) => [20i8; 583] }), (match C1 { p8 => [-113i8; 583] })));
    let mut v19: u32 = <u32 as Make>::make(85013);
    (if (match v19 { 0 => true, _ => false }) { 18446744073709551614u64 } else { 29u64 })
}
fn main() {
}
