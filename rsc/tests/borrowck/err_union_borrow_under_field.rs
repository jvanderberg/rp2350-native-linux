//@ milestone: M6
//@ expect: E0502
// G213: &u.a while &mut u.c[0] is live (an element under another field)
#[derive(Clone, Copy)]
union U { a: u32, b: f32, c: [u8; 4] }
fn main() { let mut u = U { a: 1 }; let r = unsafe { &mut u.c[0] }; let q = unsafe { &u.a }; *r = 5; println!("{}", q); }
