#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct S0 {
    f0: u64,
    f1: u8,
    f2: i64,
    f3: Option<u32>,
    f4: &'static str,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct S1 {
    f0: S0,
    f1: &'static str,
    f2: (bool, i32, i32),
    f3: S0,
}
struct S2 {
    f0: u64,
    f1: bool,
    f2: S1,
    f3: u32,
    f4: &'static str,
}
struct S3 {
    f0: [u32; 4],
    f1: Option<i64>,
    f2: (u8, bool, u64),
    f3: isize,
    f4: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    a: T,
    b: T,
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for u16 {
    fn make(n: u32) -> u16 {
        n as u16
    }
}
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
const C0: S2 = S2 { f0: 16605645737866573839, f1: true, f2: S1 { f0: S0 { f0: 0x16, f1: 0x3b, f2: 3067578237896620796i64, f3: None, f4: "rsc" }, f1: "0123456789", f2: (false, 4i32, 60i32), f3: S0 { f0: 14282543711704617503u64, f1: 188, f2: 84, f3: Some(46u32), f4: "tab\there" } }, f3: 0xedaf4a10, f4: "a" };
static G1: Pair<isize> = Pair { a: 64isize, b: 0b100001101011011110111110110101isize };
fn f5(a0: String, mut a1: [u32; 5], mut a2: S2, a3: &'static str, a4: S3) -> u16 {
    (conv_err(131072i32) as u16)
}
fn main() {
    let mut m1: Vec<u16> = vec![48u16, u16::make(15574), u16::from(C0.f2.f0.f1), 3267u16];
    let mut m6: Option<&'static str> = Some(C0.f4);
    let r20: u16 = f5(String::new(), [C0.f3, C0.f3, C0.f3, C0.f3, 0b11000100010111000111111100111011u32], S2 { ..C0 }, "ABCdef", S3 { f0: [C0.f3, C0.f3, C0.f3, 87u32], f1: None, f2: (C0.f2.f3.f1, false, C0.f2.f0.f0), f3: G1.b, f4: 748820.129295f32 });
}
