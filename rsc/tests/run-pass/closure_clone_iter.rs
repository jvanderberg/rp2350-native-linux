//@ milestone: M6
// G215: cloning an iterator that holds a closure (`map(|x| ..).clone()`),
// and a closure itself: Clone while its captures are Copy (the probe asks
// before its capture analysis; its body's obligations check it after).
fn main() {
    let v = vec![1u8, 2, 3];
    let it = v.iter().map(|x| x * 10);
    let c = it.clone();
    println!("{:?} {:?}", c.collect::<Vec<u8>>(), it.size_hint());
    let k = 3u8;
    let m = v.iter().map(move |x| x + k);
    let m2 = m.clone();
    println!("{:?} {:?}", m.collect::<Vec<u8>>(), m2.sum::<u8>());
    let f = |a: u8| a + k;
    let g = f.clone();
    println!("{}", g(1) + f(2));
}
