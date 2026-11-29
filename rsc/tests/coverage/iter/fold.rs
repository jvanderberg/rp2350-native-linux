//@ rank: 2
//@ item: fold
//@ src: std
fn main() {
    let v = vec![1, 2, 3, 4];
    let sum = v.iter().fold(0, |acc, x| acc + x);
    let s = v.iter().fold(String::new(), |acc, x| acc + &x.to_string());
    let max = v.iter().fold(i32::MIN, |m, &x| m.max(x));
    println!("{sum} {s} {max}");
    let r = v.iter().rev().fold(0, |acc, d| acc * 10 + d);
    println!("{r}");
}
