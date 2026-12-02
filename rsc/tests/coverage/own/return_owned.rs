//@ rank: 1
//@ item: return a String / Vec from a fn, ownership moves out
//@ src: Book 4.1
fn make(n: usize) -> Vec<String> {
    let mut v = Vec::new();
    for i in 0..n {
        v.push(format!("item{i}"));
    }
    v
}
fn takes_and_gives_back(s: String) -> String {
    s + "!"
}
fn main() {
    let v = make(3);
    println!("{:?}", v);
    println!("{}", takes_and_gives_back(String::from("hey")));
}
