//@ milestone: M6
//@ expect: E0506
// G213: assigning u.b while &u.a is live
#[derive(Clone, Copy)]
union U { a: u32, b: f32, c: [u8; 4] }
fn main() { let mut u = U { a: 1 }; let r = unsafe { &u.a }; u.b = 2.0; println!("{}", r); }
