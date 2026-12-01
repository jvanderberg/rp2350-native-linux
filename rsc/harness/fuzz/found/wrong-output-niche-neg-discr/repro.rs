// Option<K> with K's discriminants negative (-144, -143): None matches as Some.
#[derive(Clone, Copy, Debug)]
enum K {
    A = -144,
    B,
}
#[derive(Clone, Copy, Debug)]
enum P {
    A = 1,
    B,
}
fn k(x: Option<K>) -> u32 {
    match x {
        Some(_) => 1,
        None => 2,
    }
}
fn kb(x: Option<K>) -> u32 {
    match x {
        Some(K::B) => 0,
        Some(_) => 1,
        None => 2,
    }
}
fn p(x: Option<P>) -> u32 {
    match x {
        Some(_) => 1,
        None => 2,
    }
}
fn main() {
    println!("{} {} {}", k(None), k(Some(K::A)), k(Some(K::B)));
    println!("{} {} {}", kb(None), kb(Some(K::A)), kb(Some(K::B)));
    println!("{} {} {}", p(None), p(Some(P::A)), p(Some(P::B)));
    println!("{} {:?} {:?}", std::mem::size_of::<Option<K>>(), None::<K>, Some(K::A));
    println!("{}", None::<K>.is_none());
}
