//@ milestone: M6
//@ expect: accept
// G239: later arguments that only read an earlier one, a &mut of another value, a &mut before the value, and an inline capture (evaluated after the explicit arguments)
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
