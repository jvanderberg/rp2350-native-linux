//@ milestone: M5
// String: building, UTF-8 pushes and pops, capacities.

fn main() {
    let mut s = String::new();
    println!("[{}] {} {} {}", s.as_str(), s.len(), s.is_empty(), s.capacity());
    s.push('a');
    println!("[{}] {} {}", s.as_str(), s.len(), s.capacity());
    s.push_str("bc");
    s.push('é');
    s.push('€');
    s.push('🦀');
    println!("[{}] {} {}", s.as_str(), s.len(), s.capacity());
    println!("{:?} {:?}", s.pop(), s.pop());
    println!("[{}] {}", s.as_str(), s.len());
    s.truncate(3);
    s.truncate(10);
    println!("[{}] {}", s.as_str(), s.len());
    let mut t = String::from("hello");
    println!("{} {}", t.len(), t.capacity());
    t.push_str(", world");
    println!("[{}] {} {}", t.as_str(), t.len(), t.capacity());
    let b = t.as_bytes();
    println!("{} {}", b[0], b[b.len() - 1]);
    t.clear();
    println!("[{}] {} {}", t.as_str(), t.is_empty(), t.capacity());
    let mut u = String::with_capacity(2);
    u.push_str("abc");
    println!("{}", u.capacity());
    let bytes = u.into_bytes();
    println!("{} {}", bytes.len(), bytes[2]);
    let mut words: Vec<String> = Vec::new();
    words.push(String::from("one"));
    words.push(String::from("two"));
    words[1].push('!');
    for i in 0..words.len() {
        println!("{}", words[i].as_str());
    }
    let mut e = String::from("");
    println!("{:?}", e.pop());
    let x = String::from("x");
    if x.as_str() == "x" {
        println!("eq");
    }
}
