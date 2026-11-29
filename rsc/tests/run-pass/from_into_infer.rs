//@ milestone: M5
// From/Into whose source type is only partly known (`None`, `Ok(1.5)`,
// `Some(3)`): the one impl whose source unifies is selected, through the
// blanket Into's `U: From<T>` too, and decides the rest, before integer
// defaulting (fuzzer bug 14).
struct S(Option<u8>);
impl From<Option<u8>> for S {
    fn from(o: Option<u8>) -> S {
        S(o)
    }
}
struct R(Result<f64, &'static str>);
impl From<Result<f64, &'static str>> for R {
    fn from(r: Result<f64, &'static str>) -> R {
        R(r)
    }
}
struct W(Vec<u16>);
impl From<Vec<u16>> for W {
    fn from(v: Vec<u16>) -> W {
        W(v)
    }
}
fn show(s: &S) {
    match s.0 {
        Some(x) => println!("S(Some({}))", x),
        None => println!("S(None)"),
    }
}
fn main() {
    let a: S = None.into();
    show(&a);
    let b: R = Ok(1.5).into();
    match b.0 {
        Ok(x) => println!("R(Ok({}))", x),
        Err(e) => println!("R(Err({}))", e),
    }
    let e: R = Err("no").into();
    match e.0 {
        Ok(x) => println!("R(Ok({}))", x),
        Err(e) => println!("R(Err({}))", e),
    }
    let c = S::from(None);
    show(&c);
    // 255 fits u8 only because the impl decides the literal's type
    let d: S = Some(255).into();
    show(&d);
    let f: S = From::from(Some(7));
    show(&f);
    let w: W = Vec::new().into();
    println!("W len {}", w.0.len());
}
