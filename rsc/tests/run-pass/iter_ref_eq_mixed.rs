//@ milestone: M6
// G28: `==` (and `!=`, `<`) of references with different pointee types,
// through core's `PartialEq<&B> for &A` (`A: PartialEq<B>`): String/str.
fn main() {
    let s = String::from("a");
    let t: &str = "a";
    println!("{}", &s == t);
    println!("{}", &s == &t);
    println!("{}", "a" == &s);
    println!("{}", &s == "a");
    println!("{}", &s != "b");
    let u = String::from("b");
    println!("{} {}", &&s == &t, &u != t);
    let v = vec![String::from("x"), String::from("y")];
    println!("{}", v.iter().any(|w| w == "y"));
    println!("{:?}", v.iter().position(|w| w == &"x"));
}
