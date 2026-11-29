// False reject (plan head 9ecfe61): cloning a `&'static str` (or an
// Option<&'static str>) through a shorter borrow gives back the 'static
// reference, but rsc ties the result to the borrow: "lifetime may not live
// long enough", reported at 1:1 (no span). `h.g` without .clone() is fine.
// rustc prints "rsc Some("rsc")".
fn f(s: &&'static str) -> &'static str {
    s.clone()
}
fn g(o: &Option<&'static str>) -> Option<&'static str> {
    o.clone()
}
fn main() {
    println!("{} {:?}", f(&"rsc"), g(&Some("rsc")));
}
