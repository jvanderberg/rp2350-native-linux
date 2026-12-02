//@ milestone: M6
// G73: `for` over `&[T; N]`, `&mut [T; N]` and `[T; N]` whose T holds
// references: rs.arr_iter.N's result regions are its input's, in order
// (Iter's lifetime the `&`'s, then T's), not 'static.
fn first<'a>(a: &'a [&'a str; 2]) -> &'a str {
    for s in a {
        return s;
    }
    ""
}
fn owned(a: [&str; 2]) -> Vec<&str> {
    a.into_iter().collect()
}
fn main() {
    let a = ["x", "y"];
    for s in &a {
        println!("{}", s);
    }
    let x = 3;
    let y = 4;
    let b = [&x, &y];
    for r in &b {
        println!("{}", r);
    }
    for r in b {
        println!("{}", r);
    }
    let mut c = [&x];
    for r in &mut c {
        *r = &y;
    }
    println!("{}", c[0]);
    let s = String::from("q");
    let d = [s.as_str(), "w"];
    println!("{} {:?}", first(&d), owned(d));
}
