//@ rank: 2
//@ item: map_or, zip, or, xor, is_some_and, flatten, copied
//@ src: std
fn main() {
    let a = Some(2);
    let n: Option<i32> = None;
    println!("{} {}", a.map_or(0, |x| x * 3), n.map_or(-1, |x| x));
    println!("{:?} {:?}", a.zip(Some('c')), a.zip(n));
    println!("{:?} {:?} {:?}", n.or(Some(9)), a.or(Some(9)), a.xor(n));
    println!("{} {}", a.is_some_and(|x| x > 1), n.is_some_and(|x| x > 1));
    let nested: Option<Option<i32>> = Some(Some(4));
    println!("{:?}", nested.flatten());
    let v = vec![1, 2];
    println!("{:?}", v.first().copied());
}
