//@ milestone: M3
//@ expect: accept
// Match guards reading the scrutinee while arms bind by reference.
fn classify(o: &Option<i32>) -> i32 {
    match o {
        Some(v) if *v > 10 => 2,
        Some(v) if *v > 0 => 1,
        Some(_) => 0,
        None => -1,
    }
}

fn main() {
    let a = Some(12);
    let b = Some(3);
    let c: Option<i32> = None;
    println!("{} {} {}", classify(&a), classify(&b), classify(&c));
}
