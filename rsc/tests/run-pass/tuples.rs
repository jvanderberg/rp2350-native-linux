//@ milestone: M2
fn divmod(a: i32, b: i32) -> (i32, i32) {
    (a / b, a % b)
}

fn swap(p: (i32, &'static str)) -> (&'static str, i32) {
    (p.1, p.0)
}

fn main() {
    let (q, r) = divmod(47, 5);
    println!("{} {}", q, r);
    let t = divmod(100, 7);
    println!("{} {}", t.0, t.1);
    let s = swap((3, "three"));
    println!("{} {}", s.0, s.1);
    let nested = ((1, 2), (3, (4, 5)));
    let ((a, _), (c, (_, e))) = nested;
    println!("{} {} {}", a, c, e);
    println!("{}", (nested.1).1 .0);
    let mut m = (0, 0);
    m.0 = 5;
    m.1 += m.0 * 2;
    println!("{} {}", m.0, m.1);
    let unit = ();
    let _ = unit;
}
