//@ milestone: M5
// Option<T> methods without closures.

fn main() {
    let a: Option<i32> = Some(3);
    let n: Option<i32> = None;
    println!("{} {} {} {}", a.is_some(), a.is_none(), n.is_some(), n.is_none());
    println!("{} {}", a.unwrap(), a.expect("a"));
    println!("{} {}", a.unwrap_or(9), n.unwrap_or(9));
    println!("{:?} {:?}", a.ok_or("none"), n.ok_or("none"));
    println!("{:?} {:?}", a.as_ref(), n.as_ref());
    let mut m = Some(10);
    if let Some(x) = m.as_mut() {
        *x += 1;
    }
    println!("{:?}", m);
    println!("{:?} {:?}", m.take(), m);
    println!("{:?} {:?}", m.replace(5), m);
    println!("{:?} {:?}", m.replace(6), m);
    let mut e: Option<i32> = None;
    *e.get_or_insert(1) += 10;
    *e.get_or_insert(100) += 10;
    println!("{:?}", e);
    *e.insert(2) += 1;
    println!("{:?}", e);
    println!("{:?} {:?}", a.and(Some("x")), n.and(Some("x")));
    println!("{:?} {:?} {:?}", a.or(Some(4)), n.or(Some(4)), n.or(None));
    println!("{:?} {:?} {:?} {:?}", a.xor(None), n.xor(Some(1)), a.xor(Some(1)), n.xor(None));
    let v = 7;
    let r: Option<&i32> = Some(&v);
    println!("{:?}", r.copied());
    let s: Option<String> = Some(String::from("owned"));
    println!("{}", s.as_ref().unwrap().as_str());
    let t = s.unwrap();
    println!("{}", t.as_str());
    let mut o: Option<String> = None;
    println!("{}", o.is_none());
    o = Some(String::from("later"));
    let taken = o.take();
    println!("{} {}", o.is_none(), taken.unwrap().as_str());
}
