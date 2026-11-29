struct S0(char, Option<i32>, i8, bool, Pair<u16>);
struct S2(u64, [f64; 1], Option<f32>);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E0 {
    #[default] V0,
    V1,
    V2(i32),
}
enum E2 {
    V0(u8, u8),
}
enum E3 {
    V0(bool, u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    a: T,
    b: T,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}
const C0: i64 = -1i64;
impl S0 {
    const K2: u32 = 30;
}
impl S2 {
    const K4: i32 = -981770318;
}
fn f0(mut a0: Option<i32>, mut a1: Option<i8>, a2: &[E0], mut a3: i64, a4: &Result<Pair<u8>, u8>, a5: (E3, E2), mut a6: S0) -> Result<&'static str, &'static str> {
        {
            let mut w19: Vec<u16> = vec![call0(|| -> u16 { a6.4.a }), 29167u16, pick(true, 31u16, a6.4.a), a6.4.a, 23u16];
            println!("f0 it {:?}", w19.iter().map(|x20| { println!("f0 fx {:?}", x20); x20 }).take(0).rev().step_by(2).last());
        }
    pick::<Result<&'static str, &'static str>>((S2::K4 <= S2::K4), Ok("quote\"q"), Ok("hello"))
}
fn main_body() {
    let mut m1: [E0; 4] = [E0::V1, E0::V2(S2::K4), E0::V2(S2::K4), E0::V0];
    let mut m2: Result<Pair<u8>, u8> = Ok(Pair { a: 195u8, b: 255u8 });
    let r7: Result<&'static str, &'static str> = f0((match S0::K2 { 10..45 => Some(S2::K4), p5 @ 25u32..=33554431 => None, 0x37..=1_514_072_302 => None, 68 => Some(S2::K4), 4_294_967_265..4294967294 => Some(0x232d6816i32), _ => Some(95i32) }), None, &[m1[2], m1[(S0::K2 as usize) % 4], E0::V1], C0, &m2, (E3::V0(false, 1u8), E2::V0(2, 37)), S0('z', Some(30i32), 83, true, Pair { a: 17_858u16, b: 64_082u16 }));
}
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
fn main() -> io::Result<()> {
    main_body();
    Ok(())
}
