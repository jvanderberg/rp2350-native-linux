//@ rank: 3
//@ item: cycle().take(n)
//@ src: std
fn main() {
    let v: Vec<i32> = [1, 2, 3].iter().cycle().take(7).cloned().collect();
    println!("{:?}", v);
    let s: String = "ab".chars().cycle().skip(1).take(5).collect();
    println!("{s}");
}
