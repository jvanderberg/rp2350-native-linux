//@ rank: 2
//@ item: index out of bounds panic
//@ src: Book 9.1
fn main() {
    let v = vec![1, 2, 3];
    let i = v.len() + 7;
    println!("before");
    println!("{}", v[i]);
}
