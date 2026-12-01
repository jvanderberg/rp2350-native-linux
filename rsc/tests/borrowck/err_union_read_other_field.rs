//@ milestone: M6
//@ expect: E0503
// G213: a union's fields are one place: reading u.b while &mut u.a is live
#[derive(Clone, Copy)]
union U { a: u32, b: f32, c: [u8; 4] }
fn main() { let mut u = U { a: 1 }; let r = unsafe { &mut u.a }; let x = unsafe { u.b }; *r = 2; println!("{}", x); }
