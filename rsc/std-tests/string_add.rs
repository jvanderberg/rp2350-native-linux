// String + &str and String += &str (std-lite's Add and AddAssign impls),
// by operator: host-only until rsc dispatches operators to std::ops (then
// a run-pass test joins rsc's corpus).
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
}
