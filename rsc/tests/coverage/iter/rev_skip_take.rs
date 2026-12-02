//@ rank: 2
//@ item: rev, skip, take, step_by, chain
//@ src: std
fn main() {
    let v: Vec<i32> = (1..=10).collect();
    println!("{:?}", v.iter().rev().take(3).collect::<Vec<_>>());
    println!("{:?}", v.iter().skip(7).collect::<Vec<_>>());
    println!("{:?}", v.iter().step_by(4).collect::<Vec<_>>());
    println!("{:?}", v.iter().take(2).chain(v.iter().skip(8)).collect::<Vec<_>>());
    println!("{:?}", (0..5).rev().skip(1).collect::<Vec<_>>());
}
