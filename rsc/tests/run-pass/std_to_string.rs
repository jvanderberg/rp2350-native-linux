//@ milestone: M5
//@ std-lite: oracle-only
// ToString's blanket impl over Display: every int and float type, bool,
// char, str, String, a user Display type, through a bound, and literal
// receivers (`5.to_string()`, an inferred int, a float). (Under rustc the
// calls reach alloc's ToString, so run.sh runs only the oracle;
// host/ext_check.rs checks std-lite's against it.)
use std::fmt;

struct P {
    x: i32,
    y: i32,
}

impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

fn both<T: ToString>(a: T, b: &T) -> String {
    let mut s = a.to_string();
    s.push('/');
    s.push_str(&b.to_string());
    s
}

fn main() {
    println!("{} {} {} {} {}", i8::MIN.to_string(), (-300i16).to_string(), i32::MAX.to_string(), i64::MIN.to_string(), (-7isize).to_string());
    println!("{} {} {} {} {}", u8::MAX.to_string(), 65535u16.to_string(), u32::MAX.to_string(), u64::MAX.to_string(), 77usize.to_string());
    println!("{} {} {} {}", 1.5f32.to_string(), (-0.1f64).to_string(), 1e21f64.to_string(), (1.0f64 / 3.0).to_string());
    println!("{} {} {} {} {}", true.to_string(), false.to_string(), 'x'.to_string(), 'é'.to_string(), '🦀'.to_string());

    let s = "héllo";
    let owned = String::from("wörld");
    let t = s.to_string();
    let u = owned.to_string();
    println!("{} {} {} {} [{}]", t, t.len(), u, u.len(), "".to_string());

    let p = P { x: 3, y: -4 };
    let ps = p.to_string();
    println!("{} {}", ps, ps.len());

    let x = 5;
    let n = 2.5;
    println!("{} {} {} {} {}", 5.to_string(), x.to_string(), n.to_string(), 2.25.to_string(), (-3).to_string());

    println!("{} {} {}", both(12u8, &34), both('a', &'b'), both(P { x: 1, y: 2 }, &p));
    let r = &&"deep";
    println!("{}", r.to_string());

    let mut grown = 100.to_string();
    grown.push_str(&grown.clone());
    println!("{} {}", grown, grown.len());
}
