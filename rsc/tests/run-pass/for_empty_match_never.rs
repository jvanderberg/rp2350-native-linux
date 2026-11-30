//@ milestone: M6
// G118: `match e {}` on an empty enum (the Infallible idiom) is
// exhaustive; rsc said E0004 "`_` not covered".
enum Never {}
fn f(r: Result<u32, Never>) -> u32 {
    match r {
        Ok(x) => x,
        Err(e) => match e {},
    }
}
fn g(n: Never) -> String { match n {} }
fn h(v: Vec<Result<u8, Never>>) -> u32 {
    let mut s = 0;
    for r in v { s += match r { Ok(b) => b as u32, Err(e) => match e {} }; }
    s
}
fn main() {
    let _ = g;
    println!("{} {}", f(Ok(7)), h(vec![Ok(1), Ok(2)]));
}
