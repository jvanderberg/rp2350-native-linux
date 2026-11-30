//@ milestone: M6
//@ std-lite: oracle-only
// G52: Option<&T>::cloned (Option<&mut T>'s waits on rsc's E0592 for
// inherent impls on Option<&T> and Option<&mut T>).
fn main() {
    let names = vec![String::from("ann"), String::from("bo")];
    let first: Option<String> = names.first().cloned();
    let none: Option<String> = names.get(5).cloned();
    let v = vec![vec![1, 2], vec![3]];
    let m: Option<Vec<i32>> = v.iter().max_by_key(|x| x.len()).cloned();
    println!("{:?} {:?} {:?} {:?}", first, none, m, v);
}
