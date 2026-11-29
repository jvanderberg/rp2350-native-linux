//@ rank: 3
//@ item: fill, iter_mut assignment
//@ src: std
fn main() {
    let mut v = vec![0; 5];
    v.fill(7);
    println!("{:?}", v);
    for (i, x) in v.iter_mut().enumerate() {
        *x *= i as i32;
    }
    println!("{:?}", v);
    let mut a = [1u8; 3];
    a[1..].fill(9);
    println!("{:?}", a);
}
