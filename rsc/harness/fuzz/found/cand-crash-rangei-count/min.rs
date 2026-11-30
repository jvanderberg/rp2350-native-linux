struct S0 {
}
struct S2 {
}
struct S3 {
    f0: Result<bool, u8>,
    f1: Option<char>,
    f2: Option<usize>,
    f3: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E0 {
    #[default] V0,
    V1,
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for u64 {
    fn make(n: u32) -> u64 {
        n as u64
    }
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
impl From<Result<bool, u8>> for S3 {
    fn from(x: Result<bool, u8>) -> S3 {
        S3 { f0: x, f1: Some('\n'), f2: Some(4294967294usize), f3: -46.646f64 }
    }
}
const C0: [i32; 19] = [0x49i32; 19];
impl S0 {
    const K3: i32 = -10;
}
impl S2 {
    const K4: i64 = 65i64;
}
fn f3(a0: &Option<u32>, a1: E0) -> (u64,) {
    let v1: S3 = (Ok((C0[(S2::K4 as usize) % 19] == S0::K3))).into();
    let r6: u8 = 32u8;
    let mut k33: u32 = 0;
    let v35: f32 = 'l34: loop {
        k33 += 1;
        if k33 > 2 {
            break 'l34 call1(|c36| -> f32 { (if (' '.to_ascii_lowercase()).is_numeric() { (if false { 6.22e-20f32 } else { 799905.706886f32 }) } else { (on_ref(&(-653447.2162f32), |c38| *c38)).trunc() }) }, v1.f3);
        }
    };
    {
        let r69 = (2 as usize)..=('b68: { if ((v1.f3).trunc()).is_nan() { break 'b68 (62_234u16 as usize); } 3867725210usize });
        println!("f3 ri {}", r69.clone().count());
    }
    (('b79: { if (((r6 as char)).to_digit(10) == Some(3)) { break 'b79 <u64 as Make>::make(49097); } ('b80: { if 'ß'.is_ascii_graphic() { break 'b80 ('b81: { if (v35 < v35) { break 'b81 1948164997946054278u64; } 32u64 }); } 79u64 }) }),)
}
fn main_body() {
    let mut m13: Option<u32> = Some(87u32);
    let r15: (u64,) = f3(&m13, call0(|| E0::V1));
}
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
fn main() -> io::Result<()> {
    main_body();
    Ok(())
}
