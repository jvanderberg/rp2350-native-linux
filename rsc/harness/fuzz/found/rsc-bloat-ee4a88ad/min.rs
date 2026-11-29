//@ max-text: 6732
#[derive(Clone, Copy, Debug, PartialOrd, Ord)]
struct S0 {
    f0: Result<i8, i32>,
    f1: usize,
    f2: (i64, u64),
    f3: i64,
    f4: i8,
}
struct S2 {
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for usize {
    fn make(n: u32) -> usize {
        n as usize
    }
}
impl PartialEq for S0 {
    fn eq(&self, other: &Self) -> bool {
        self.f0 == other.f0 && self.f1 == other.f1 && self.f2 == other.f2 && self.f3 == other.f3
    }
}
impl Eq for S0 {}
fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}
impl S2 {
    const K0: u32 = 1898980151u32;
}
fn main() {
    let mut m3: [i32; 5] = [372_275_605i32; 5];
    let mut v9: S0 = pick::<S0>((89usize > <usize as Make>::make(85257)), S0 { f0: Ok(-53i8), f1: 81usize, f2: (3870203017347849311i64, 0b111u64), f3: 7311132840020963956, f4: 35 }, S0 { f0: Err(m3[(S2::K0 as usize) % 5]), f1: 218_596_432, f2: (0x51i64, 0x0u64), f3: 81i64, f4: 72i8 });
    let v22: [bool; 394] = pick((3.75e10f32 <= -64.173), [false; 394], pick(same(&v9, &v9), [false; 394], [false; 394]));
}
