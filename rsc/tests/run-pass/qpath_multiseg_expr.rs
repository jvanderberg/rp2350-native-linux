//@ milestone: M6
// G177: a qualified path whose trait has a module path (A's q01_multiseg_expr)
//@ rank: 3
//@ item: `<T as path::Trait>::f` in an expression (a multi-segment trait path)
fn main() {
    println!("{}", <i32 as std::str::FromStr>::from_str("7").unwrap());
    let v = <Vec<i32> as std::iter::FromIterator<i32>>::from_iter(1..4);
    println!("{:?} {}", v, <u8 as std::default::Default>::default());
}
