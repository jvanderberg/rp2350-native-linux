//@ milestone: M6
//@ std-lite: oracle-only
// G224: <[T]>::split, rsplit and splitn, as mc-rs splits byte paths:
// empty items at the ends and between adjacent matches, from the back,
// a count, size_hint and Debug.
fn parts(p: &[u8]) -> Vec<&[u8]> {
    p.split(|&c| c == b'/').collect()
}

fn main() {
    let s: &[u8] = b"a/bc//d";
    println!("{:?}", parts(s));
    println!("{:?} {:?} {:?}", parts(b""), parts(b"/"), parts(b"/usr/lib/"));
    let names: Vec<String> = s.split(|c| *c == b'/').filter(|p| !p.is_empty()).map(|p| String::from_utf8(p.to_vec()).unwrap()).collect();
    println!("{:?}", names);
    let v = [1, 0, 2, 3, 0, 4];
    let mut it = v.split(|x| *x == 0);
    println!("{:?} {:?}", it.size_hint(), it);
    println!("{:?} {:?} {:?}", it.next(), it.next_back(), it.size_hint());
    println!("{:?} {:?} {:?}", it.next(), it.next(), it.size_hint());
    let r: Vec<&[i32]> = v.rsplit(|x| *x == 0).collect();
    println!("{:?}", r);
    let n: Vec<&[i32]> = v.splitn(2, |x| *x == 0).collect();
    println!("{:?} {:?}", n, v.splitn(0, |x| *x == 0).next());
    let mut sn = v.splitn(5, |x| *x > 2);
    println!("{:?} {:?}", sn.size_hint(), sn.next());
    let mut calls = 0;
    let c = v.split(|x| {
        calls += 1;
        *x == 3
    }).count();
    println!("{} {}", c, calls);
    let total: i32 = v.split(|x| *x == 0).map(|p| p.iter().sum::<i32>()).sum();
    println!("{} {:?}", total, v[..0].rsplit(|x| *x == 0).next());
}
