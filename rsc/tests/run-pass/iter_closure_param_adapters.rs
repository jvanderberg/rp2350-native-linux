//@ milestone: M6
// G26c (Z): a closure's params after an adapter, its expected signature
// `FnMut(Self::Item)` normalized before the params are checked: a body
// that derefs one, and ref patterns that bind through one.
fn main() {
    let w: Vec<u64> = vec![1, 2, 3, 4];
    let a: Vec<u8> = w.iter().take(2).map(|x| *x as u8).collect();
    let b: Vec<&u64> = w.iter().skip(1).filter(|&&x| x > 2).collect();
    let c: Vec<u64> = w.iter().enumerate().map(|(i, &x)| x + i as u64).collect();
    let d: Vec<u64> = w.iter().zip(w.iter().rev()).map(|(&p, &q)| p * q).collect();
    let e = w.iter().skip(1).fold(0, |acc, &x| acc + x);
    let f = w.iter().skip(1).min_by_key(|&&x| 10 - x);
    let g = w.iter().step_by(2).any(|&x| x == 3);
    let h: Vec<u64> = w.iter().chain(w.iter()).filter(|x| **x % 2 == 0).map(|&x| x).collect();
    println!("{:?} {:?} {:?} {:?} {} {:?} {} {:?}", a, b, c, d, e, f, g, h);
}
