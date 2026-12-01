//@ milestone: M6
// `C.a.b` of a constant is that field's value (G221, Z's
// rsc-bloat-ee4a88ad): scalars, strings, Options, arrays and tuples, as
// operands and as places (borrowed, indexed, a method's receiver).
#[derive(Clone, Copy, Debug, PartialEq)]
struct S0 {
    f0: u64,
    f1: u8,
    f2: i64,
    f3: Option<u32>,
    f4: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct S1 {
    f0: S0,
    f1: &'static str,
    f2: (bool, i32, [i16; 3]),
    f3: S0,
}

const A: S0 = S0 { f0: 0x16, f1: 0x3b, f2: -3067578237896620796, f3: None, f4: "rsc" };
const C: S1 = S1 { f0: A, f1: "0123456789", f2: (false, -4, [7, -8, 9]), f3: S0 { f0: u64::MAX, f1: 188, f2: 84, f3: Some(46), f4: "tab\there" } };
static G: S1 = C;

struct K;
impl K {
    const P: (u8, (char, &'static str)) = (3, ('x', "yz"));
}

fn show(s: &S0) -> String {
    format!("{}/{}", s.f4, s.f1)
}

fn main() {
    let a = C.f3.f3;
    let b = C.f0.f2;
    let c: u32 = C.f3.f3.unwrap() + C.f3.f1 as u32;
    println!("{:?} {} {} {}", a, b, c, C.f3.f0);
    println!("{} {} {:?}", C.f1.len(), C.f3.f4, C.f2.2);
    let r = &C.f2.2;
    let i = C.f2.2[1];
    let mut arr = C.f2.2;
    arr[0] += 1;
    println!("{:?} {} {:?} {}", r, i, arr, C.f2.0 || C.f2.1 < 0);
    println!("{} {} {}", show(&C.f3), show(&C.f0), C.f0 == A);
    println!("{} {} {}", K::P.0, K::P.1 .0, K::P.1 .1);
    println!("{:?} {}", G.f3.f3, G.f2.1);
    let mut s = String::from(C.f0.f4);
    s.push_str(C.f1);
    println!("{}", s);
}
