//@ rank: 2
//@ item: matching through & (default binding modes), &x patterns
//@ src: Book 18.3
fn main() {
    let v = vec![Some(1), None, Some(3)];
    for item in &v {
        match item {
            Some(n) => print!("{} ", n + 1),
            None => print!("- "),
        }
    }
    for &x in [1, 2, 3].iter() {
        print!("{} ", x * 10);
    }
    let pair = &(1, "a");
    let (n, s) = pair;
    println!("{n} {s}");
    let words = vec![String::from("a"), String::from("bc")];
    for w in &words {
        match w.len() { 1 => print!("one "), _ => print!("more ") }
    }
    println!();
}
