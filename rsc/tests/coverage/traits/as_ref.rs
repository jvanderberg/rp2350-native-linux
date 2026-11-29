//@ rank: 3
//@ item: fn f<S: AsRef<str>>(s: S), Into<String> params
//@ src: std
fn shout<S: AsRef<str>>(s: S) -> String { s.as_ref().to_uppercase() }
fn greet(name: impl Into<String>) -> String { let mut s: String = name.into(); s.push('!'); s }
fn total<T: AsRef<[i32]>>(xs: T) -> i32 { xs.as_ref().iter().sum() }
fn main() {
    println!("{} {}", shout("a"), shout(String::from("b")));
    println!("{} {}", greet("x"), greet(String::from("y")));
    println!("{} {}", total(vec![1, 2]), total([3, 4]));
}
