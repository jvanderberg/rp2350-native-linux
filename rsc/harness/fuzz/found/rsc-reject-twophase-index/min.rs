struct S1(Pair<i16>, u64, i32, u8);
struct S3 {
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum E1 {
    #[default] V1,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
enum K1 {
    #[default] V0 = -235,
}
#[derive(Clone, PartialEq)]
struct D1 {
    v: u16,
}
#[derive(Clone, PartialEq)]
struct H0 {
    g0: D1,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Pair<T> {
    b: T,
}
impl S3 {
    fn f4(&self, a0: Pair<E1>, a1: S1, mut a2: Option<[i32; 2]>, a3: u64, mut a4: Vec<i32>, a5: H0, a6: &mut S3, a7: Pair<K1>) -> u16 {
                a4.push(a4[0]);
        a5.g0.v
    }
}
fn main() {
}
