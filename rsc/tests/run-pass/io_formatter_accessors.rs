//@ milestone: M6
// G81: Formatter's width, precision, alternate, sign_plus, fill and
// sign_aware_zero_pad, sign_minus and align reach a user Display.
use std::fmt;
struct P(i32);
impl fmt::Display for P {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let z = if f.sign_aware_zero_pad() { "z" } else { "" };
        let s = if f.alternate() { format!("P#{}", self.0) } else if f.sign_plus() && self.0 >= 0 { format!("+{}", self.0) } else { format!("{}", self.0) };
        if let Some(p) = f.precision() { write!(f, "[p{}]", p)?; }
        write!(f, "<{:?} {:?}>", f.width(), f.fill())?;
        f.write_str(z)?;
        if f.sign_minus() { f.write_str("m")?; }
        match f.align() { Some(fmt::Alignment::Left) => f.write_str("L")?, Some(fmt::Alignment::Right) => f.write_str("R")?, Some(fmt::Alignment::Center) => f.write_str("C")?, None => {} }
        f.pad(&s)
    }
}
fn main() {
    println!("{}|{:>8}|{:#}|{:+}|{:*^9.2}|{:w$}|", P(3), P(4), P(5), P(6), P(7), P(8), w = 6);
    println!("{:08}|{:+.3}|{:-^5}|{:#>4}", P(1), P(-2), P(3), P(-4));
}
