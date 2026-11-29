//@ milestone: M5
//@ expect: accept
// Fuzz bug 19: `*b = v` gives the contents a move path of their own, then
// `b` moves on one path only. Nothing was moved out of the contents (no
// box_free), so the Box is dropped whole, by its flag.

fn f(c: bool) -> i32 {
    let mut b: Box<i32> = Box::new(5);
    *b = 7;
    if c {
        let m: Box<i32> = b;
        println!("moved {}", *m);
    }
    0
}

struct P {
    a: String,
    n: u32,
}

fn g(c: bool) -> u32 {
    let mut b = Box::new(P { a: String::from("x"), n: 1 });
    b.n = 2;
    b.a = String::from("y");
    if c {
        let m = b;
        return m.n + m.a.len() as u32;
    }
    0
}

fn h(c: bool) {
    let mut b = Box::new(String::from("x"));
    *b = String::from("y");
    let mut v = Vec::new();
    if c {
        v.push(b);
    }
    println!("{}", v.len());
}

fn main() {
    println!("{} {}", f(true), f(false));
    println!("{} {}", g(true), g(false));
    h(true);
    h(false);
}
