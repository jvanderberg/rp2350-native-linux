//@ rank: 2
//@ item: ok_or, filter, take, replace, as_ref, as_mut, get_or_insert_with
//@ src: std
fn main() {
    let a = Some(5);
    println!("{:?} {:?}", a.ok_or("none"), None::<i32>.ok_or("none"));
    println!("{:?} {:?}", a.filter(|x| x % 2 == 0), a.filter(|x| x % 2 == 1));
    let mut b = Some(3);
    let t = b.take();
    println!("{:?} {:?}", t, b);
    let mut c = Some(1);
    let old = c.replace(2);
    println!("{:?} {:?}", old, c);
    let mut d = Some(String::from("x"));
    if let Some(s) = d.as_mut() { s.push('y'); }
    println!("{:?}", d.as_deref());
    let mut e: Option<Vec<i32>> = None;
    e.get_or_insert_with(Vec::new).push(1);
    println!("{:?}", e);
}
