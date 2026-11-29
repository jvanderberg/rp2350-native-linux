//@ rank: 1
//@ item: iter(), into_iter(), iter_mut()
//@ src: Book 13.2
fn main() {
    let mut v = vec![String::from("a"), String::from("b")];
    for s in v.iter() { print!("{s} "); }
    for s in v.iter_mut() { s.push('!'); }
    let lens: Vec<usize> = v.iter().map(|s| s.len()).collect();
    let owned: Vec<String> = v.into_iter().map(|s| s + "?").collect();
    println!("{:?} {:?}", lens, owned);
}
