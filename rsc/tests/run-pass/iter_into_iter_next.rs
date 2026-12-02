//@ milestone: M6
// std's IntoIterator beside its blanket impl: `v.into_iter().next()`
// unannotated, in a generic body too (G2's method form), a projection
// inferred at a call (G18), and `for` over a Vec, `&Vec` and an iterator.
fn firsts<T: Copy>(v: Vec<Option<T>>) -> bool {
    v.into_iter().next().is_some()
}
fn first_of<X: IntoIterator>(x: X) -> X::IntoIter {
    x.into_iter()
}
fn main() {
    let v = vec![3, 4];
    let mut it = v.into_iter();
    let a = it.next();
    println!("{:?} {:?}", a, it.next());
    println!("{} {}", firsts(vec![Some(1u8)]), firsts::<u8>(Vec::new()));
    let mut w = first_of(vec![String::from("w")]);
    println!("{:?}", w.next());
    let names = vec![String::from("a"), String::from("bc")];
    let mut n = 0;
    for s in &names {
        n += s.len();
    }
    for s in names {
        n += s.len() * 10;
    }
    for x in vec![1u8, 2].into_iter() {
        n += x as usize * 100;
    }
    println!("{}", n);
}
