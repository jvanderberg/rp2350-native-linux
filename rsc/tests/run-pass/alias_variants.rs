//@ milestone: M5
// An enum's variants through a type alias (rustc's type_alias_enum_variants):
// `fmt::Result::Ok(())` and `fmt::Result::Err(fmt::Error)` as values and in
// patterns. (rsc has no user type aliases; fmt::Result is the alias.)
use std::fmt;
struct P(bool);
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if !self.0 {
            return fmt::Result::Err(fmt::Error);
        }
        f.write_str("P")?;
        fmt::Result::Ok(())
    }
}
fn check(r: fmt::Result) -> &'static str {
    match r {
        fmt::Result::Ok(()) => "ok",
        fmt::Result::Err(_) => "err",
    }
}
fn main() {
    println!("{} {} {}", P(true), check(fmt::Result::Ok(())), check(fmt::Result::Err(fmt::Error)));
}
