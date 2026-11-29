// False reject (plan head ef40308): From/Into whose argument leaves a type to
// infer from the impl. rustc picks the one `impl From<Option<u8>> for S`
// (and From<Result<..>> for R) and infers None's, Ok's and 3's types from it.
// rsc: `None.into()`, `Ok(1.5).into()`, `S::from(None)`: E0282 "type
// annotations needed"; `Some(3).into()`: E0277 "the trait bound
// `Option<i32>: Into<S>` is not satisfied" (the literal fixed as i32 first).
// rustc prints "S(None) R(Ok(1.5)) S(None) S(Some(3))".
#[derive(Debug)]
struct S(Option<u8>);
impl From<Option<u8>> for S {
    fn from(x: Option<u8>) -> S {
        S(x)
    }
}
#[derive(Debug)]
struct R(Result<f64, &'static str>);
impl From<Result<f64, &'static str>> for R {
    fn from(x: Result<f64, &'static str>) -> R {
        R(x)
    }
}
fn main() {
    let a: S = None.into();
    let b: R = Ok(1.5).into();
    let c = S::from(None);
    let d: S = Some(3).into();
    println!("{:?} {:?} {:?} {:?}", a, b, c, d);
}
