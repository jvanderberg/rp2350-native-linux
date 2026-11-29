//@ milestone: M5
// String::insert, insert_str and remove at byte indices on char
// boundaries, with ASCII and 2-, 3- and 4-byte chars.
fn main() {
    let mut s = String::from("ac");
    s.insert(1, 'b');
    s.insert(0, '<');
    s.insert(s.len(), '>');
    println!("{} {}", s, s.len());
    s.insert(2, 'é');
    s.insert(0, '€');
    s.insert(s.len(), '🦀');
    println!("{} {}", s, s.len());
    s.insert_str(3, "--");
    s.insert_str(0, "");
    s.insert_str(s.len(), "end");
    println!("{} {}", s, s.len());
    let c = s.remove(0);
    let d = s.remove(1);
    println!("{} {} {} {}", c, d, s, s.len());
    let e = s.remove(s.len() - 7);
    println!("{} {}", e, s);
    let mut t = String::new();
    t.insert_str(0, "héllo");
    t.insert(0, 'H');
    let x = t.remove(1);
    let y = t.remove(1);
    println!("{} {} {}", x, y, t);
    while !t.is_empty() {
        let c = t.remove(0);
        print!("{}.", c);
    }
    println!("{}", t.len());
}
