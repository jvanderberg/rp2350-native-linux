//@ rank: 1
//@ item: filter, then collect or count
//@ src: Book 13.2
fn main() {
    let v = vec![1, 2, 3, 4, 5, 6];
    let evens: Vec<&i32> = v.iter().filter(|x| *x % 2 == 0).collect();
    let n = v.iter().filter(|&&x| x > 2).count();
    println!("{:?} {n}", evens);
    let odds: Vec<i32> = v.into_iter().filter(|x| x % 2 == 1).collect();
    println!("{:?}", odds);
}
