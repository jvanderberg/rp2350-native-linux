//@ rank: 2
//@ item: insert, remove, swap_remove, truncate, clear
//@ src: std
fn main() {
    let mut v = vec![1, 2, 3, 4, 5];
    v.insert(1, 10);
    println!("{:?}", v);
    let r = v.remove(0);
    println!("{r} {:?}", v);
    let s = v.swap_remove(0);
    println!("{s} {:?}", v);
    v.truncate(2);
    println!("{:?}", v);
    v.clear();
    println!("{:?} {}", v, v.len());
}
