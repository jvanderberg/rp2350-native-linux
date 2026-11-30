//@ rank: 2
//@ item: for_each
//@ src: std
fn main() {
    let v = vec![1, 2, 3];
    v.iter().for_each(|x| print!("{x} "));
    let mut total = 0;
    (0..4).for_each(|i| total += i);
    println!("{total}");
}
