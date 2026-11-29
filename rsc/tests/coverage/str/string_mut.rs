//@ rank: 2
//@ item: insert, remove, pop, truncate, clear, retain
//@ src: std
fn main() {
    let mut s = String::from("hello");
    s.insert(0, '>');
    s.insert_str(1, "> ");
    println!("{s}");
    let r = s.remove(0);
    println!("{r} {s}");
    println!("{:?} {s}", s.pop());
    s.truncate(3);
    println!("{s}");
    let mut t = String::from("a1b2c3");
    t.retain(|c| c.is_alphabetic());
    println!("{t}");
    t.clear();
    println!("[{t}] {}", t.is_empty());
}
