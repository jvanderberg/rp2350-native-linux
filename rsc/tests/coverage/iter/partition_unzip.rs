//@ rank: 3
//@ item: partition, unzip
//@ src: std
fn main() {
    let v = vec![1, 2, 3, 4, 5];
    let (even, odd): (Vec<i32>, Vec<i32>) = v.iter().partition(|&&x| x % 2 == 0);
    println!("{:?} {:?}", even, odd);
    let pairs = vec![(1, 'a'), (2, 'b')];
    let (nums, chars): (Vec<i32>, Vec<char>) = pairs.into_iter().unzip();
    println!("{:?} {:?}", nums, chars);
}
