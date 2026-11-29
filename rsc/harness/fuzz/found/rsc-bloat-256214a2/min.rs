//@ max-text: 4096
struct S0([i32; 6], i32, f32);
struct S3(Option<usize>, [i64; 4], f32, [u64; 3]);
struct D0 {
    id: u32,
    v: f32,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}
static G0: [u16; 17] = [65u16; 17];
impl S3 {
    const K2: u8 = 109;
}
impl S0 {
    fn f5(&self) -> D0 {
        for i2 in 0..G0.len() {
                let mut v3: [u8; 663] = pick(same(&i2, &2147483648), [163u8; 663], pick((-17816i16 > 3452), [S3::K2; 663], [S3::K2; 663]));
        }
        let mut v30: f32 = 135751.79921f32;
        D0 { id: 19, v: v30 }
    }
}
fn main() {
}
