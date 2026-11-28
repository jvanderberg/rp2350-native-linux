//@ milestone: M3
//@ expect: accept
// A `&'static str` taken from a struct outlives the struct.
struct P {
    name: &'static str,
}

fn main() {
    let n;
    {
        let p = P { name: "bo" };
        n = p.name;
    }
    println!("{}", n);
}
