struct S1(Option<f32>);
enum E0 {
    V0 { x0: u32, x1: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum K0 {
    #[default] V0,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for u64 {
    fn make(n: u32) -> u64 {
        n as u64
    }
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
use std::cmp::Ordering;
static G1: bool = true;
impl S1 {
    fn f2(&self, a0: E0, a1: Option<u32>, a2: &mut K0, a3: Option<(i64, i32, i16)>) -> Option<E0> {
            {
                let mut w47: Vec<u64> = Vec::from([(if '\n'.is_ascii_alphabetic() { u64::make(21273) } else { 86u64 }), ('b48: { if (0x86873cfcu32 <= 0x91234a1a) { break 'b48 (3_626_686_780_079_796_201u64 ^ 68719476736u64); } 92u64 }), 2u64]);
                println!("f2 it {:?}", w47.into_iter().map(|x49| { println!("f2 fx {:?}", x49); x49 }).skip(5).map(|x50: u64| (match (x50).cmp(&((147 * (0x32u16 & 255)) as u64)) { Ordering::Less => pick::<u64>(G1, 0x0u64, x50), Ordering::Equal => x50, Ordering::Greater => 0b1u64 })).collect::<Vec<u64>>());
            }
        Some(E0::V0 { x0: 1073741824, x1: G1 })
    }
}
fn main() {
    let mut m4: S1 = S1(None);
    let mut m5: K0 = K0::V0;
    let r7: Option<E0> = m4.f2(E0::V0 { x0: 97, x1: G1 }, None, &mut m5, twice(|c6: Option<(i64, i32, i16)>| -> Option<(i64, i32, i16)> { c6 }, None));
}
