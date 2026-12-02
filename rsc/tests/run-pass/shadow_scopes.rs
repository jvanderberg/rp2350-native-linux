//@ milestone: M5
// Name lookup through shadowing and scopes (typeck's per-name chains of
// locals): a shadowed binding comes back when the inner one's block,
// match arm, `if let` or loop ends; or-pattern bindings; a nested fn's
// own locals; params.
fn f(x: u32, y: u32) -> u32 {
    let a = x;
    let x = x + 10;
    let r = {
        let x = x * 2;
        let y = y + x;
        y
    };
    let m = match (a, 7) {
        (0, x) | (x, 0) => x,
        (y, x) if { let x = y; x > 100 } => x,
        (y, _) => y + x,
    };
    fn c(x: u32) -> u32 { let y = 2; x + y }
    let s = if let Some(y) = Some(x + 1) { y } else { y };
    let mut t = 0;
    for x in 0..3 {
        let t2 = x + t;
        t = t2;
    }
    a + x + y + r + m + c(100) + s + t
}
fn main() {
    let x = 1;
    {
        let x = "inner";
        println!("{}", x);
    }
    println!("{} {}", x, f(x, 5));
}
