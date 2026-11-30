//@ milestone: M6
// G117: a struct literal's turbofish (`P::<Vec<u8>> { .. }`) gives the
// ADT's written arguments; G6's hidden ones (`U::IntoIter`) follow.
struct P<U: IntoIterator> { x: Option<U::IntoIter>, n: u32 }
struct Q<T> { v: Vec<T> }
enum E<T> { A { t: T }, B }
fn main() {
    let p = P::<Vec<u8>> { x: Some(vec![1u8, 2].into_iter()), n: 3 };
    let s: u32 = p.x.map_or(0, |it| it.map(|b| b as u32).sum());
    let q = Q::<i64> { v: Vec::new() };
    let e = E::A::<char> { t: 'k' };
    let f = E::<u8>::B;
    let g = E::<u8>::A { t: 9 };
    let k = match (e, f, g) { (E::A { t }, E::B, E::A { t: u }) => format!("{}{}", t, u), _ => String::new() };
    println!("{} {} {} {}", s, p.n, q.v.len(), k);
}
