//@ rank: 4
//@ item: dedup_by_key, splice, split_off
//@ src: std
fn main() {
    let mut v = vec![10, 11, 20, 21, 30];
    v.dedup_by_key(|x| *x / 10);
    println!("{:?}", v);
    let mut w = vec![1, 2, 3, 4];
    let removed: Vec<i32> = w.splice(1..3, [7, 8, 9]).collect();
    println!("{:?} {:?}", w, removed);
    let tail = w.split_off(3);
    println!("{:?} {:?}", w, tail);
}
