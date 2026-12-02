//@ milestone: M6
// B-hunt: array::from_fn closures borrowing (and one mutating) locals, fuse, Duration sums, a cloned map iterator, around later uses of what they borrowed
use std::time::Duration;
fn main() {
    let names = vec![String::from("a"), String::from("bb"), String::from("ccc")];
    let lens: [usize; 3] = std::array::from_fn(|i| names[i].len());
    let refs: [&str; 3] = std::array::from_fn(|i| names[i].as_str());
    let mut total = 0;
    let sq: [u32; 4] = std::array::from_fn(|i| { total += i; (i * i) as u32 });
    total += 1;
    let mut it = names.iter().fuse();
    let first = it.next();
    let rest: Vec<&String> = it.collect();
    let d = Duration::from_millis(1500);
    let ds = [Duration::from_secs(1), d];
    let sum: Duration = ds.iter().sum();
    let longest = ds.iter().max().copied().unwrap();
    let mut w = vec![1, 2, 3];
    let c = w.iter().map(|x| x * 2);
    let c2 = c.clone();
    let a: Vec<i32> = c.collect();
    let b: Vec<i32> = c2.collect();
    w.push(4);
    println!("{:?} {:?} {:?} {} {:?} {:?} {:?} {:?} {:?} {:?} {:?}", lens, refs, sq, total, first, rest, d.as_secs() * 1000 + d.subsec_millis() as u64, sum.as_secs() * 1000 + sum.subsec_millis() as u64, longest.as_secs(), a, b);
    println!("{:?}", w);
}
