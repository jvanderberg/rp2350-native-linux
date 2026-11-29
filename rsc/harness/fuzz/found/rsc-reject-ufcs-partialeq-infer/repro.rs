// False reject (rsc/sema f9213dd): UFCS PartialEq::eq/ne whose right operand
// is an untyped Option/Result literal. rustc infers Rhs (and None's T) from
// the one impl, `Option<T>: PartialEq`; rsc says E0282 "type annotations
// needed" at the call. `a == None` and `PartialEq::eq(&a, &Some(1u8))` are fine.
// rustc prints "false false".
fn main() {
    let a: Option<u8> = Some(1);
    let r: Result<i64, u8> = Ok(2);
    println!("{} {}", PartialEq::eq(&a, &None), PartialEq::ne(&r, &Ok(2)));
}
