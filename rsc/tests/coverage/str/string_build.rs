//@ rank: 1
//@ item: String::new, from, to_string, push_str, push
//@ src: Book 8.2
fn main() {
    let mut s = String::new();
    s.push_str("foo");
    s.push('!');
    let t = String::from("bar");
    let u = "baz".to_string();
    let w = "qux".to_owned();
    let x: String = "quux".into();
    println!("{s} {t} {u} {w} {x}");
    let n = 42.to_string();
    let f = 1.5.to_string();
    println!("{n} {f}");
}
