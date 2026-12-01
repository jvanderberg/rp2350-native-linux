struct S0(bool, Option<i32>);
#[derive(Clone, Copy, Debug, PartialEq)]
enum E0 {
    V0,
    V1,
    V2,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum K0 {
    V0 = -144,
    V1,
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
impl S0 {
    fn f3(self, a0: Option<K0>, a1: &K0) -> E0 {
        let Some(K0::V0) = a0 else { return (match a0 { Some(K0::V1) => E0::V0, Some(p7) => E0::V0, None => E0::V2, _ => E0::V0 }); };
        E0::V1
    }
}
fn main() {
    let mut m17: K0 = K0::V1;
    let r20: E0 = (S0(true, None)).f3(None, &m17);
    println!("f3 -> {:?}", r20);
}
