//@ milestone: M5
// Clone keeps the lifetimes: a reference's clone is the reference (a
// copy), and a derived clone of a type with lifetimes has them (the
// generated rs.clone.N is `fn(&'1 T<'a>) -> T<'a>`). (Fuzz bug 13.)
fn f(s: &&'static str) -> &'static str {
    s.clone()
}
fn g(o: &Option<&'static str>) -> Option<&'static str> {
    o.clone()
}
fn k<'a>(s: &&'a str) -> &'a str {
    s.clone()
}
#[derive(Clone, Debug)]
struct N(u8);
#[derive(Clone, Debug)]
struct W<'a>(&'a str, N);
fn w<'a>(x: &W<'a>) -> W<'a> {
    x.clone()
}
#[derive(Clone, PartialEq)]
struct D1 {}
struct H0 {
    g0: D1,
    g1: &'static str,
}
impl Clone for H0 {
    fn clone(&self) -> Self {
        H0 { g0: self.g0.clone(), g1: self.g1.clone() }
    }
}
fn main() {
    println!("{} {:?}", f(&"rsc"), g(&Some("rsc")));
    let owned = String::from("abc");
    let r = k(&owned.as_str());
    let x = W(r, N(7));
    let y = w(&x);
    let h = H0 { g0: D1 {}, g1: "h" }.clone();
    println!("{} {:?} {} {}", r, y, h.g1, h.g0 == D1 {});
}
