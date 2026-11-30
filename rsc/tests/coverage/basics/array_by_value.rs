//@ rank: 2
//@ item: arrays by value: `for x in [..]`, `[..].into_iter()`, `arr.map(..)`, `Default`, Debug of nested arrays
//@ src: std (edition 2021)
fn main() {
    let mut t = 0;
    for x in [1, 2, 3] { t += x; }
    let names: Vec<String> = ["a", "b"].into_iter().map(String::from).collect();
    let sq = [1, 2, 3].map(|x| x * x);
    let z: [i32; 3] = Default::default();
    let m = [[0u8; 2]; 2];
    println!("{} {:?} {:?} {:?} {:?}", t, names, sq, z, m);
}
