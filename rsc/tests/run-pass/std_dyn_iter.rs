//@ milestone: M6
//@ std-lite: oracle-only
// G132: &mut dyn Iterator and Box<dyn Iterator> as iterators (adapters,
// sum, collect, nth, position, count, size_hint, filter through a fn
// taking &mut dyn), and &mut of a sized iterator (take, find).
fn pos<I: Iterator<Item = u32>>(mut i: I) -> Option<usize> { i.position(|x| x == 8) }
fn cnt<I: Iterator<Item = u32>>(i: I) -> usize { i.count() }
fn evens(it: &mut dyn Iterator<Item = u32>) -> Vec<u32> { it.filter(|x| x % 2 == 0).collect() }
fn main() {
    let mut b: Box<dyn Iterator<Item = u32>> = Box::new(0..4);
    let r: &mut dyn Iterator<Item = u32> = &mut *b;
    let s: u32 = r.map(|x| x * 2).sum();
    println!("{} {:?}", s, b.next());
    let b2: Box<dyn Iterator<Item = u32>> = Box::new((10..20).step_by(3));
    let v: Vec<u32> = b2.map(|x| x + 1).collect();
    println!("{:?}", v);
    let mut c = 0..10u32;
    println!("{:?} {:?}", evens(&mut c), c.next());
    let mut d: Box<dyn Iterator<Item = u32>> = Box::new(vec![5, 6, 7, 8].into_iter());
    let rd: &mut dyn Iterator<Item = u32> = &mut *d;
    println!("{:?} {:?} {} {:?}", rd.nth(1), pos(&mut *rd), cnt(&mut *rd), d.size_hint());
    let mut e = 1..=5u32;
    let t: u32 = (&mut e).take(2).sum();
    println!("{} {:?} {:?}", t, e.next(), (&mut e).find(|x| *x > 3));
    let bs = Box::new(1..5u32);
    let mut bv = Box::new(vec![1u8, 2, 3].into_iter());
    bv.next();
    println!("{} {:?} {:?}", bs.map(|x| x * 2).sum::<u32>(), bv.size_hint(), bv.collect::<Vec<u8>>());
    let inner: Box<dyn Iterator<Item = u32>> = Box::new(7..9);
    let mut bb = Box::new(inner);
    println!("{:?} {:?}", bb.next(), bb.last());
}
