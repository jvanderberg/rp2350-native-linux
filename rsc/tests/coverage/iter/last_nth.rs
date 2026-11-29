//@ rank: 3
//@ item: last, nth, nth_back
//@ src: std
fn main() {
    let v = vec![1, 2, 3, 4];
    println!("{:?} {:?} {:?}", v.iter().last(), v.iter().nth(1), v.iter().nth(10));
    println!("{:?}", v.iter().nth_back(0));
    let mut it = v.iter();
    it.nth(1);
    println!("{:?}", it.next());
    println!("{:?}", "a b c".split(' ').last());
}
