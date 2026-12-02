//@ milestone: M5
// String + &str and String += &str: std-lite's Add and AddAssign impls,
// reached by the operators; a `&String`, `&Box<String>` or `&&str` right
// operand deref-coerced to `&str` (the one impl's Rhs, as rustc).
fn main() {
    let a = String::from("ab");
    let b = a + "cd";
    println!("{} {}", b, b.len());
    let t = String::from("ef");
    let c = b + &t + "!";
    println!("{} {}", c, t);
    let mut d = String::new();
    d += "x";
    d += &c;
    d += "";
    println!("{}", d);
    let mut e = String::from("é");
    for _ in 0..3 {
        e += "€";
    }
    let f = e.clone() + "🦀";
    println!("{} {} {}", e, f, f.len());
    let bx = Box::new(String::from("[box]"));
    let r = &"[ref]";
    let mut g = f + &bx + r;
    g += &bx;
    g += &r;
    println!("{} {}", g, g.len());
}
