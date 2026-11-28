//@ milestone: M3
//@ expect: accept
// Returning a reference to a field of a borrowed struct.
struct P {
    name: &'static str,
    age: u32,
}

fn age(p: &P) -> &u32 {
    &p.age
}

fn name(p: &P) -> &'static str {
    p.name
}

fn main() {
    let p = P { name: "ann", age: 30 };
    let a = age(&p);
    let n = name(&p);
    println!("{} {}", n, a);
}
