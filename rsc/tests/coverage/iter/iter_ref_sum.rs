//@ rank: 2
//@ item: iter().sum::<i32>() over &i32, max().unwrap() deref
//@ src: std
fn main() {
    let v = vec![3, 1, 4];
    let s: i32 = v.iter().sum();
    let m: i32 = *v.iter().max().unwrap();
    let mm = v.iter().max().unwrap() + 1;
    let doubled: i32 = v.iter().map(|&x| x * 2).sum();
    println!("{s} {m} {mm} {doubled}");
}
