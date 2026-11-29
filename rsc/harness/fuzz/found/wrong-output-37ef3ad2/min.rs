#[derive(Clone, Copy, Debug, PartialEq)]
enum K0 {
    V0 = -195,
}
struct D0 {
    id: u32,
    v: i16,
}
struct D1 {
    id: u32,
    v: i64,
}
impl Drop for D1 {
    fn drop(&mut self) {
        println!("drop D1 {} {}", self.id, self.v);
    }
}
struct D2 {
    id: u32,
    v: i8,
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T {
    if c { a } else { b }
}
trait Make {
    fn make(n: u32) -> Self;
}
impl Make for i32 {
    fn make(n: u32) -> i32 {
        n as i32
    }
}
static G0: K0 = K0::V0;
fn f2(a0: D0, a1: &[i64], a2: Option<f64>, mut a3: f32, mut a4: Result<f64, K0>) -> D2 {
    let v37: i8 = i8::MAX;
    D2 { id: 16, v: v37 }
}
fn main() {
    let mut m4: D1 = D1 { id: 28, v: (G0 as i64) };
    let mut m8: [i64; 5] = [-3_593_336_923_825_209_177i64; 5];
    let r9: D2 = f2(D0 { id: 29, v: pick(true, 4511i16, 11i16) }, &m8, Some(87.726f64), 2.0f32, Ok(-51.195f64));
    let mut m10: ([i32; 1], K0) = ([68i32; 1], G0);
    m4.id &= m4.id;
    let mut k16: u32 = 0;
    let v17: u64 = loop {
        k16 += 1;
        if k16 > 5 {
            break pick::<u64>(true, 88u64, { let b18: u64 = 11319587451466471466u64; b18 });
        }
    };
    if (i32::make(r9.id) == m10.0[(v17 as usize) % 1]) {
        let v35: D1 = m4;
    }
}
