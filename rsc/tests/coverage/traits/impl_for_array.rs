//@ rank: 3
//@ item: a user trait for `[T; N]`: `impl<T: Display, const N: usize> Tr for [T; N]` (G3)
//@ src: std-style impls
use std::fmt::Display;
trait Joined { fn joined(&self) -> String; }
impl<T: Display, const N: usize> Joined for [T; N] {
    fn joined(&self) -> String {
        let mut s = String::new();
        for (i, x) in self.iter().enumerate() {
            if i > 0 { s.push('-'); }
            s += &x.to_string();
        }
        s
    }
}
fn main() {
    println!("{} {} {}", [1, 2, 3].joined(), ["a"; 2].joined(), [1.5].joined());
}
