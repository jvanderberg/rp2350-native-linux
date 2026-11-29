//@ milestone: M5
//@ edition: 2024
// drop_temps_lazy_bool.rs under edition 2024, with let chains: each
// operand of the chain is a terminating scope too.
#![allow(unused_must_use)]

struct D(u32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn g(_: &D) -> bool {
    false
}
fn t(_: &D) -> bool {
    true
}
fn h(n: u32) -> bool {
    println!("h{}", n);
    true
}
fn k(_: &D, b: bool) -> bool {
    b
}
fn main() {
    let x = g(&D(1)) || h(1);
    println!("x {}", x);
    let y = t(&D(2)) && h(2);
    println!("y {}", y);
    let z = (g(&D(3)) || true) && h(3);
    println!("z {}", z);
    let w = g(&D(4)) || t(&D(5)) && h(4);
    println!("w {}", w);
    let v = k(&D(6), g(&D(7)) || h(5)) && h(6);
    println!("v {}", v);
    let u = k(&D(8), t(&D(9)) && h(7));
    println!("u {}", u);
    let a = (g(&D(20)) || t(&D(21))) && h(15);
    println!("a {}", a);
    let b = k(&D(22), t(&D(23)) && t(&D(24))) && h(16);
    println!("b {}", b);
    let e = t(&D(25)) && t(&D(26)) && h(17);
    println!("e {}", e);
    if t(&D(10)) && h(8) {
        println!("then 10");
    }
    if g(&D(11)) || h(9) {
        println!("then 11");
    }
    let mut i = 0;
    while t(&D(13)) && i < 1 {
        println!("body 13");
        i += 1;
    }
    let mut j = 0;
    while j < 1 && t(&D(14)) {
        println!("body 14");
        j += 1;
    }
    match t(&D(15)) && h(10) {
        true => println!("arm 15"),
        false => {}
    }
    t(&D(16)) && h(11);
    println!("end 16");
    let s = !g(&D(17)) && h(12);
    println!("s {}", s);
    let r = { t(&D(18)) && h(13) };
    println!("r {}", r);
    let q = (t(&D(19)) && h(14)) == true;
    println!("q {}", q);
    let o = Some(1);
    if let Some(n) = o && t(&D(30)) && h(n) {
        println!("then 30");
    }
    if t(&D(31)) && let Some(n) = o && k(&D(32), n == 1) {
        println!("then 31");
    }
    let mut c = 0;
    while let Some(_) = o && t(&D(33)) && c < 1 {
        println!("body 33");
        c += 1;
    }
}
