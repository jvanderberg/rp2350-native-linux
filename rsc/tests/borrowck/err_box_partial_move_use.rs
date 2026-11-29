//@ milestone: M5
//@ expect: E0382
// M5 5b: a field moved out of a Box: the Box is partly moved (rustc: "use
// of partially moved value").

struct P {
    a: String,
    n: u32,
}

fn main() {
    let p = Box::new(P { a: String::from("x"), n: 1 });
    let a = p.a;
    drop(p);
    let _ = a.len();
}
