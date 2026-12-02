//@ rank: 3
//@ item: drain(..), drain(1..3)
//@ src: std
fn main() {
    let mut v = vec![1, 2, 3, 4, 5];
    let d: Vec<i32> = v.drain(1..3).collect();
    println!("{:?} {:?}", d, v);
    let all: Vec<i32> = v.drain(..).collect();
    println!("{:?} {:?}", all, v);
}
