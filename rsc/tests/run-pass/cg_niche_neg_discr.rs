//@ milestone: M6
// G202: Option<K> with K's discriminants negative (-144, -143; J's -3, -2:
// an i8 tag), in registers (a parameter, a call's return, an array element
// copied out): the niche sat sign-extended and None matched as Some.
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
#[derive(Clone, Copy, Debug)]
enum J {
    A = -3,
    B,
}
fn j(x: Option<J>) -> u32 {
    match x {
        Some(J::A) => 0,
        Some(_) => 1,
        None => 2,
    }
}
#[inline(never)]
fn mk(b: bool) -> Option<K> {
    if b {
        Some(K::A)
    } else {
        None
    }
}
fn main() {
    println!("{} {} {}", k(None), k(Some(K::A)), k(Some(K::B)));
    println!("{} {} {}", kb(None), kb(Some(K::A)), kb(Some(K::B)));
    println!("{} {} {}", p(None), p(Some(P::A)), p(Some(P::B)));
    println!("{} {:?} {:?}", std::mem::size_of::<Option<K>>(), None::<K>, Some(K::A));
    println!("{}", None::<K>.is_none());
    println!("{} {} {}", j(None), j(Some(J::A)), j(Some(J::B)));
    let y = mk(false);
    println!("{}", match y { Some(_) => 1, None => 2 });
    let n: Option<K> = None;
    let a = [n, Some(K::B)];
    println!("{} {}", k(a[0]), kb(a[1]));
}
