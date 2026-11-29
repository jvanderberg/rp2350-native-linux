//@ rank: 1
//@ item: enumerate
//@ src: Book 3.5
fn main() {
    let v = vec!["a", "b", "c"];
    for (i, x) in v.iter().enumerate() {
        print!("{i}={x} ");
    }
    println!();
    let idx: Vec<(usize, char)> = "xyz".chars().enumerate().collect();
    println!("{:?}", idx);
}
