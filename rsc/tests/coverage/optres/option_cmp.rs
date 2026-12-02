//@ rank: 3
//@ item: comparing Options, Some(3) > None, max of Options
//@ src: std
fn main() {
    println!("{} {} {}", Some(3) > None, Some(1) < Some(2), None::<i32> == None);
    let v = vec![Some(2), None, Some(7)];
    println!("{:?} {:?}", v.iter().max(), v.iter().min());
    println!("{}", Some("a") == Some("a"));
}
