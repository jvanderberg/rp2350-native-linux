//@ rank: 3
//@ item: Vec<Box<dyn Fn(i32) -> i32>>
//@ src: Book 19.5
fn main() {
    let mut fs: Vec<Box<dyn Fn(i32) -> i32>> = Vec::new();
    for k in 1..=3 {
        fs.push(Box::new(move |x| x * k));
    }
    fs.push(Box::new(|x| -x));
    let out: Vec<i32> = fs.iter().map(|f| f(10)).collect();
    println!("{:?}", out);
}
