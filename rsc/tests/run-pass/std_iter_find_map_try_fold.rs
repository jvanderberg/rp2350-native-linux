//@ milestone: M6
//@ std-lite: oracle-only
// G56: find_map and try_fold (with Option and Result), stopping early.
fn main() {
    let words = ["x", "12", "y", "7"];
    let first: Option<i32> = words.iter().find_map(|w| w.parse().ok());
    println!("{:?} {:?}", first, words.iter().find_map(|w| if w.len() > 5 { Some(w) } else { None }));
    let v = [1u8, 2, 3, 250];
    let sum: Option<u8> = v.iter().try_fold(0u8, |acc, &x| acc.checked_add(x));
    let small: Option<u8> = v[..3].iter().try_fold(0u8, |acc, &x| acc.checked_add(x));
    println!("{:?} {:?}", sum, small);
    let mut it = ["3", "4", "five", "6"].iter();
    let r: Result<i32, String> = it.try_fold(1, |acc, s| match s.parse::<i32>() {
        Ok(n) => Ok(acc * n),
        Err(_) => Err(format!("bad {}", s)),
    });
    println!("{:?} {:?}", r, it.next());
    let ok: Result<i32, ()> = [1, 2, 3, 4].iter().try_fold(0, |a, b| Ok(a + b));
    println!("{:?}", ok);
}
