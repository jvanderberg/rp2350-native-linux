//@ milestone: M6
//@ expect: E0505
//@ known: S, B: a callee's bound (`U: From<T>`) relates its type arguments' regions only through the impl it selects, which never reaches borrowck (G205)
// G205: the reflexive `From<T> for T` behind `Into`.
fn main() { let s = String::from("x"); let o: Option<&str> = Some(s.as_str()).into(); drop(s); println!("{:?}", o); }
