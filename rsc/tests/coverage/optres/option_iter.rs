//@ rank: 2
//@ item: Option in a for, iter(), .into_iter().flatten()
//@ src: std
fn main() {
    let a = Some(3);
    for x in a { println!("got {x}"); }
    let total: i32 = a.iter().sum();
    let v = vec![Some(1), None, Some(5)];
    let s: i32 = v.iter().flatten().sum();
    let w: Vec<i32> = a.into_iter().chain(None).collect();
    println!("{total} {s} {:?}", w);
}
