//@ milestone: M6
//@ expect: accept
// G213: shared borrows of two fields together, a struct's other field beside its union, and loans that end before another field is used
#[derive(Clone, Copy)]
union U { a: u32, b: f32, c: [u8; 4] }
struct S { t: u8, u: U }
fn main() {
    let mut s = S { t: 0, u: U { a: 1 } };
    let r = &mut s.t; let q = unsafe { &s.u.b }; *r += 1; println!("{} {}", q, s.t);
    let mut u = U { a: 3 }; let a = unsafe { &u.a }; let b = unsafe { &u.b }; println!("{} {}", a, b);
    let m = unsafe { &mut u.c }; m[0] = 1; let n = unsafe { u.a }; println!("{}", n);
    u.b = 1.5; let k = unsafe { &mut u.a }; *k += 1; unsafe { u.c[1] = 9; } println!("{}", unsafe { u.a });
}
