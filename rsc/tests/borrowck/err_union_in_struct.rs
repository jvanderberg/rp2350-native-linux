//@ milestone: M6
//@ expect: E0502
// G213: a union inside a struct: &s.u.b while &mut s.u.a is live
#[derive(Clone, Copy)]
union U { a: u32, b: f32, c: [u8; 4] }
struct S { t: u8, u: U }
fn main() { let mut s = S { t: 0, u: U { a: 1 } }; let r = unsafe { &mut s.u.a }; let p = unsafe { &s.u.b }; *r += 1; println!("{}", p); }
