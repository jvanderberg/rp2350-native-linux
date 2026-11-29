//@ rank: 1
//@ item: len, is_empty, chars().count()
//@ src: Book 8.2
fn main() {
    let s = String::from("héllo");
    let e = String::new();
    println!("{} {} {} {}", s.len(), s.chars().count(), e.is_empty(), s.is_empty());
    println!("{}", "".len());
}
