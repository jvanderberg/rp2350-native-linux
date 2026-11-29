//@ rank: 1
//@ item: vec![], Vec::new, push, pop, len, index
//@ src: Book 8.1
fn main() {
    let mut v: Vec<i32> = Vec::new();
    v.push(5);
    v.push(6);
    v.push(7);
    let w = vec![1, 2, 3];
    println!("{} {} {}", v.len(), v[0], w[2]);
    println!("{:?} {:?}", v.pop(), v);
    let third: &i32 = &w[2];
    println!("{third}");
}
