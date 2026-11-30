//@ milestone: M6
// B-hunt (G3, G136): const-generic impls returning borrows through fn-pointer filters and &dyn Fn, two-phase pushes onto a Vec<Box<dyn Debug>>, Box<dyn Fn(&str) -> &str>
use std::fmt::Debug;
trait Evens { fn evens(&self) -> std::iter::Filter<std::slice::Iter<'_, i32>, fn(&&i32) -> bool>; }
fn even(x: &&i32) -> bool { **x % 2 == 0 }
impl<const N: usize> Evens for [i32; N] {
    fn evens(&self) -> std::iter::Filter<std::slice::Iter<'_, i32>, fn(&&i32) -> bool> { self.iter().filter(even as fn(&&i32) -> bool) }
}
trait Pick { fn pick<'s>(&'s self, f: &dyn Fn(&i32) -> bool) -> Vec<&'s i32>; }
impl<const N: usize> Pick for [i32; N] {
    fn pick<'s>(&'s self, f: &dyn Fn(&i32) -> bool) -> Vec<&'s i32> { self.iter().filter(|x| f(x)).collect() }
}
struct Bag { items: Vec<Box<dyn Debug>> }
impl Bag {
    fn push_len(&mut self) { self.items.push(Box::new(self.items.len())); }
    fn last(&self) -> Option<&dyn Debug> { self.items.last().map(|b| &**b) }
}
fn apply<'a>(fs: &[Box<dyn Fn(&'a str) -> &'a str>], s: &'a str) -> Vec<&'a str> { fs.iter().map(|f| f(s)).collect() }
fn main() {
    let a = [1, 2, 3, 4, 6];
    let e: Vec<&i32> = a.evens().collect();
    let lim = 2;
    let big = a.pick(&|x| *x > lim);
    println!("{:?} {:?}", e, big);
    let mut b = Bag { items: Vec::new() };
    b.push_len(); b.push_len();
    b.items.push(Box::new(b.items.len() * 10));
    println!("{:?} {}", b.last(), b.items.len());
    let fs: Vec<Box<dyn Fn(&str) -> &str>> = vec![Box::new(|s| s.trim()), Box::new(|s| &s[..1])];
    let src = String::from(" hi ");
    let outs = apply(&fs, &src);
    println!("{:?}", outs);
    let mut v = vec![1usize];
    v.push(v.len());
    v.extend(v.clone());
    let n = v.iter().copied().max().unwrap();
    v[n] += 1;
    println!("{:?}", v);
}
