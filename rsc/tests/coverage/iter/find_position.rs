//@ rank: 2
//@ item: find, position, find_map
//@ src: std
fn main() {
    let v = vec![1, 5, 8, 12];
    println!("{:?} {:?}", v.iter().find(|&&x| x > 6), v.iter().find(|&&x| x > 100));
    println!("{:?}", v.iter().position(|&x| x == 8));
    let words = ["apple", "7", "x"];
    println!("{:?}", words.iter().find_map(|w| w.parse::<i32>().ok()));
    println!("{:?}", v.into_iter().find(|x| x % 4 == 0));
}
