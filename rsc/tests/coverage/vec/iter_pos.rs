//@ rank: 2
//@ item: iter().position, iter().rposition
//@ src: std
fn main() {
    let v = vec![3, 7, 2, 7, 1];
    println!("{:?} {:?}", v.iter().position(|&x| x == 7), v.iter().rposition(|&x| x == 7));
    println!("{:?}", v.iter().position(|&x| x > 100));
}
