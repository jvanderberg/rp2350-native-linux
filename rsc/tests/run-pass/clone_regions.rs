//@ milestone: M5
// Clone keeps the lifetimes: a reference's clone is the reference (a
// copy), and a derived clone of a type with lifetimes has them (the
// generated rs.clone.N is `fn(&'1 T<'a>) -> T<'a>`), and so does one of
// a generic type over a reference (Option, Result, a derived generic
// struct; Copy or not). (Fuzz bug 13.)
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
#[derive(Clone, Debug)]
struct P<T>(T, N);
fn oh(o: &Option<(&'static str, N)>) -> Option<(&'static str, N)> {
    o.clone()
}
fn op(o: &P<&'static str>) -> P<&'static str> {
    o.clone()
}
fn oq<'a>(o: &Option<P<&'a str>>) -> Option<P<&'a str>> {
    o.clone()
}
fn or<'a>(o: &Result<&'a str, N>) -> Result<&'a str, N> {
    o.clone()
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
    let rk = k(&owned.as_str());
    let x = W(rk, N(7));
    let y = w(&x);
    let h = H0 { g0: D1 {}, g1: "h" }.clone();
    println!("{} {:?} {} {}", rk, y, h.g1, h.g0 == D1 {});
    println!("{:?} {:?} {:?} {:?}", oh(&Some(("a", N(1)))), op(&P("b", N(2))), oq(&Some(P(rk, N(3)))), or(&Ok("d")));
}
