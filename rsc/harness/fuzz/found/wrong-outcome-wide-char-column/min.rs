struct D2 {
    id: u32,
    v: u64,
}
fn call0<R, F: Fn() -> R>(f: F) -> R {
    f()
}
fn call1<A, R, F: Fn(A) -> R>(f: F, a: A) -> R {
    f(a)
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
fn f1(a0: Box<bool>, a1: D2) -> Result<bool, u64> {
    let mut v5: usize = 1_054_865_652;
    let mut o10: Option<u32> = Some(1);
    while let Some(n11) = o10 {
        o10 = if n11 == 0 { None } else { Some(n11 - 1) };
        let mut v27: usize = ('b28: { if '中'.is_ascii_whitespace() { break 'b28 32usize; } (call1(|c29: usize| c29, v5)).checked_mul(v5).unwrap() });
    }
    call1(|c36: Result<bool, u64>| -> Result<bool, u64> { c36 }, Ok(true))
}
fn main() {
    let r5: Result<bool, u64> = f1(Box::new((10u32 == 0)), D2 { id: 2, v: call0(|| 0x101u64) });
}
