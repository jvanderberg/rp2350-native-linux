//@ rank: 2
//@ item: concat() and join(&0) on Vec<Vec<T>>
//@ src: std
fn main() {
    let vv = vec![vec![1, 2], vec![3], vec![]];
    let flat: Vec<i32> = vv.concat();
    println!("{:?}", flat);
    let joined = vv.join(&0);
    println!("{:?}", joined);
    let ss = vec![vec!["a", "b"], vec!["c"]];
    println!("{:?}", ss.concat());
}
