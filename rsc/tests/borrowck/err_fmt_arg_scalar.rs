//@ milestone: M6
//@ expect: E0502
//@ known: borrowck: E0503 for E0502 (a scalar argument is formatted by value, a read, where rustc borrows it)
// G194: a scalar formatted while a &mut of it, an earlier argument, is live
fn main() { let mut n = 5; let x = &mut n; println!("{} {}", x, n); }
