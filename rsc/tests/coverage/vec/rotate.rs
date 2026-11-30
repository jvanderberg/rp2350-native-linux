//@ rank: 3
//@ item: rotate_left, rotate_right
//@ src: std
fn main() {
    let mut v = vec![1, 2, 3, 4, 5];
    v.rotate_left(2);
    println!("{:?}", v);
    v.rotate_right(1);
    println!("{:?}", v);
}
