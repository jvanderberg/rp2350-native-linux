//@ rank: 4
//@ item: scan, inspect, map_while
//@ src: std
fn main() {
    let running: Vec<i32> = [1, 2, 3, 4].iter().scan(0, |acc, &x| { *acc += x; Some(*acc) }).collect();
    println!("{:?}", running);
    let s: i32 = [1, 2].iter().inspect(|x| print!("saw {x} ")).sum();
    println!("{s}");
    let mw: Vec<i32> = ["1", "2", "x", "4"].iter().map_while(|s| s.parse().ok()).collect();
    println!("{:?}", mw);
}
