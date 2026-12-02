//@ rank: 1
//@ item: == across String/&str, <, sorting strings
//@ src: std
fn main() {
    let a = String::from("apple");
    let b = "apple";
    println!("{} {} {}", a == b, b == a, a == "apple");
    println!("{} {}", "apple" < "banana", a.as_str() > "Apple");
    let mut v = vec!["pear", "apple", "fig"];
    v.sort();
    println!("{:?}", v);
    let mut w = vec![String::from("b"), String::from("a")];
    w.sort();
    println!("{:?} {}", w, a.cmp(&String::from("b")) == std::cmp::Ordering::Less);
}
