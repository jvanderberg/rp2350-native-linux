//@ milestone: M6
//@ std-lite: oracle-only
// 3.7's Iterator methods: inspect (by next, next_back and fold), the
// adapters already there, sum/product/min/max over references, and
// Option's IntoIterator.
fn main() {
    let v = vec![3, 1, 4, 1, 5, 9, 2, 6];
    let mut seen = Vec::new();
    let w: Vec<&i32> = v.iter().inspect(|x| seen.push(**x)).collect();
    println!("{:?} {:?}", w, seen);
    let mut log = Vec::new();
    let n = v.iter().inspect(|x| log.push(**x)).skip(2).step_by(2).count();
    println!("{} {:?}", n, log);
    let mut back = Vec::new();
    let mut it = v.iter().inspect(|x| back.push(**x));
    let (a, b, c) = (it.next_back(), it.next(), it.nth(2));
    println!("{:?} {:?} {:?} {} {:?}", a, b, c, it.len(), it.size_hint());
    drop(it);
    println!("{:?}", back);
    let s: i32 = v.iter().sum();
    let p: i64 = v.iter().map(|x| *x as i64).product();
    let pr: i32 = [2, 3, 7].iter().product();
    println!("{} {} {} {:?} {:?}", s, p, pr, v.iter().max(), v.iter().min());
    let words = ["pear", "fig", "apple", "kiwi"];
    println!("{:?} {:?}", words.iter().max(), words.iter().min());
    println!("{:?} {:?}", v.iter().last(), v.iter().skip(3).nth(1));
    let z: Vec<(i32, char)> = v.iter().copied().zip("abc".chars()).collect();
    println!("{:?}", z);
    let ch: Vec<i32> = v.iter().take(2).chain(v.iter().skip(6)).copied().collect();
    println!("{:?}", ch);
    let sb: Vec<usize> = (0..20).step_by(7).collect();
    println!("{:?}", sb);

    let some = Some(String::from("x"));
    let none: Option<String> = None;
    for s in &some {
        println!("ref {}", s);
    }
    let mut u = vec![String::from("a")];
    u.extend(some.clone());
    u.extend(none.clone());
    println!("{:?} {} {}", u, u.len(), u.capacity());
    let mut cnt = 0;
    for s in some {
        cnt += s.len();
    }
    for _ in none {
        cnt += 100;
    }
    let flat: Vec<i32> = vec![Some(1), None, Some(3)].into_iter().flatten_opt();
    println!("{} {:?}", cnt, flat);

    let mut m = Some(5);
    if let Some(x) = m.iter_mut().next() {
        *x += 1;
    }
    if let Some(x) = m.iter_mut().next() {
        *x *= 10;
    }
    let mut ok: Result<i32, String> = Ok(2);
    let err: Result<i32, String> = Err(String::from("e"));
    if let Some(x) = ok.iter_mut().next() {
        *x += 40;
    }
    ok.iter_mut().for_each(|x| *x += 1);
    let mut got = Vec::new();
    for x in &ok {
        got.push(*x);
    }
    for x in &err {
        got.push(*x);
    }
    for x in ok.clone() {
        got.push(x * 2);
    }
    got.extend(err.clone());
    got.extend(ok.clone());
    println!("{:?} {:?} {:?} {}", m, ok, got, err.into_iter().len());
}
trait FlattenOpt {
    fn flatten_opt(self) -> Vec<i32>;
}
impl<I: Iterator<Item = Option<i32>>> FlattenOpt for I {
    fn flatten_opt(self) -> Vec<i32> {
        let mut out = Vec::new();
        for o in self {
            for x in o {
                out.push(x);
            }
        }
        out
    }
}
