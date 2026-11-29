//@ rank: 1
//@ item: {:?} of Vec<i32>, Vec<String>, Vec<(i32, char)>
//@ src: Book 8.1
fn main() {
    let a = vec![1, 2, 3];
    let b = vec![String::from("x"), String::from("y z")];
    let c = vec![(1, 'a'), (2, 'b')];
    let d: Vec<Vec<u8>> = vec![vec![], vec![1]];
    let e: Vec<f64> = vec![1.0, 2.5];
    println!("{:?} {:?} {:?} {:?} {:?}", a, b, c, d, e);
}
