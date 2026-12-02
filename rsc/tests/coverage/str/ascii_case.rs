//@ rank: 2
//@ item: to_ascii_uppercase, to_ascii_lowercase, eq_ignore_ascii_case
//@ src: std
fn main() {
    let s = "Hello, World";
    println!("{} {}", s.to_ascii_uppercase(), s.to_ascii_lowercase());
    println!("{}", "HeLLo".eq_ignore_ascii_case("hello"));
    let mut m = String::from("abc");
    m.make_ascii_uppercase();
    println!("{m}");
}
