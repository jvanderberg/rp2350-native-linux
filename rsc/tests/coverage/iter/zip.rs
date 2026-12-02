//@ rank: 2
//@ item: zip
//@ src: std
fn main() {
    let a = [1, 2, 3];
    let b = vec!["one", "two", "three", "four"];
    for (x, y) in a.iter().zip(b.iter()) {
        print!("{x}:{y} ");
    }
    println!();
    let dot: i32 = a.iter().zip(&a).map(|(x, y)| x * y).sum();
    let pairs: Vec<(char, i32)> = "ab".chars().zip(1..).collect();
    println!("{dot} {:?}", pairs);
}
