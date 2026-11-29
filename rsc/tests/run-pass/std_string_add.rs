//@ milestone: M5
// String + &str and String += &str: std-lite's Add and AddAssign impls,
// reached by the operators. (`s + &t` with t: String, rustc's deref
// coercion of the right operand, isn't here yet: rsc's E0369.)
fn main() {
    let a = String::from("ab");
    let b = a + "cd";
    println!("{} {}", b, b.len());
    let t = String::from("ef");
    let c = b + t.as_str() + "!";
    println!("{} {}", c, t);
    let mut d = String::new();
    d += "x";
    d += c.as_str();
    d += "";
    println!("{}", d);
    let mut e = String::from("é");
    for _ in 0..3 {
        e += "€";
    }
    let f = e.clone() + "🦀";
    println!("{} {} {}", e, f, f.len());
}
