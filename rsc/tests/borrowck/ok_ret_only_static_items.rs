//@ milestone: M6
//@ expect: accept
// G214: a return-only type parameter's regions come from the inputs'
// types part by part: 'static items stay 'static, two iter_mut items
// don't overlap, and a map closure's &mut upvar isn't in the items.
fn main() {
    let mut v: Vec<&'static str> = vec!["a", "bb"];
    let s = v.iter().copied().next().unwrap();
    let all: Vec<&str> = v.iter().copied().collect();
    let m = v.iter().map(|x| *x).max_by_key(|x| x.len()).unwrap();
    v.push("c");
    let mut w = vec![1, 2];
    let mut log = Vec::new();
    let got = w.iter().map(|x| { log.push(*x); x * 2 }).collect::<Vec<_>>();
    log.push(0);
    w.push(3);
    let mut it = w.iter_mut();
    let a = it.next().unwrap();
    let b = it.next().unwrap();
    *a += *b;
    let words = String::from("p q");
    let mut parts = words.split(' ');
    let p0 = parts.next().unwrap();
    let p1 = parts.next().unwrap();
    let k = v.iter().rev().skip(0).chain(std::iter::once(&"y")).map(|s| *s).next().unwrap();
    v.push("d");
    println!("{} {:?} {} {:?} {:?} {:?} {} {} {} {:?}", s, all, m, got, log, w, p0, p1, k, v);
}
