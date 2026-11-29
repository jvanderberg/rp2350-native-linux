//@ rank: 2
//@ item: #[allow(dead_code)], #[allow(unused)], #[inline], #[cfg(test)] mod tests
//@ src: RBE 17
#![allow(dead_code)]
#[allow(unused_variables)]
fn unused(x: i32) {}
#[inline]
fn fast(x: i32) -> i32 { x + 1 }
#[inline(always)]
fn faster(x: i32) -> i32 { x + 2 }
#[must_use]
fn important() -> i32 { 3 }
#[derive(Debug)]
#[allow(non_camel_case_types)]
struct snake_type;
#[deprecated]
fn old() {}
fn main() {
    #[allow(unused_mut)]
    let mut v = 1;
    println!("{} {} {} {:?} {v}", fast(1), faster(1), important(), snake_type);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_works() {
        assert_eq!(fast(1), 2);
    }
}
