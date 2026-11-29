//@ rank: 3
//@ item: use std::fmt::Result as FmtResult
//@ src: Book 7.4
use std::fmt::Result as FmtResult;
use std::io::Result as IoResult;
use std::collections::HashMap as Map;
mod a { pub fn f() -> i32 { 1 } }
use a::f as one;
fn g() -> FmtResult { Ok(()) }
fn h() -> IoResult<i32> { Ok(2) }
fn main() {
    let mut m: Map<i32, i32> = Map::new();
    m.insert(1, 1);
    println!("{} {:?} {:?} {}", one(), g(), h().unwrap(), m.len());
}
