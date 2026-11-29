//@ rank: 2
//@ item: map(ToString::to_string), map(i32::abs), map(String::from)
//@ src: std
fn double(x: i32) -> i32 { x * 2 }
fn main() {
    let v: Vec<i32> = vec![-1, 2, -3];
    let a: Vec<i32> = v.iter().map(|x| x.abs()).collect();
    let b: Vec<i32> = v.iter().copied().map(i32::abs).collect();
    let c: Vec<String> = v.iter().map(ToString::to_string).collect();
    let d: Vec<String> = vec!["a", "b"].into_iter().map(String::from).collect();
    let e: Vec<i32> = v.iter().copied().map(double).collect();
    let f: Vec<usize> = vec!["ab", "c"].iter().map(|s| s.len()).collect();
    println!("{:?} {:?} {:?} {:?} {:?} {:?}", a, b, c, d, e, f);
}
