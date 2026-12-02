//@ milestone: M6
// G239: format arguments with later arguments that run code (the shared borrow write_fmt takes for an earlier non-scalar argument)
fn bump(v: &mut Vec<i32>) -> usize { v.push(0); v.len() }
fn main() {
    let mut v = vec![1, 2];
    let mut w = vec![3];
    let s = String::from("hi");
    println!("{:?} {} {}", v, v.len(), s.to_uppercase());
    println!("{} {:?}", bump(&mut v), v);
    println!("{:?} {}", v, bump(&mut w));
    println!("{s} {} {:?}", s.len(), w.first());
    let n = v.pop();
    println!("{:?} {:?} {}", n, v, v.iter().sum::<i32>());
}
