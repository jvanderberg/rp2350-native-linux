enum E1 {
}
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
enum E3 {
    #[default] V2,
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
fn dy_boxed(n: u32, odd: bool) -> Box<dyn Iterator<Item = u32>> {
    if odd {
        Box::new((0..n).filter(|x| x % 2 == 1))
    } else {
        Box::new(0..n)
    }
}
fn div_u32(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { a / b }
}
fn f5(a0: &E3, a1: &mut [u32], mut a2: E1, a3: &[i64]) -> i64 {
    {
        let mut di1 = dy_boxed((div_u32(52u32, 14u32)) & 15, true);
        println!("f5 di {:?} {:?}", di1.next(), di1.map(|x| x * 3).collect::<Vec<u32>>());
    }
    let v3: usize = (62isize as usize);
    (a3[v3 % a3.len()]).checked_add(a3[v3 % a3.len()]).unwrap_or(50i64)
}
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
fn main() -> io::Result<()> {
    Ok(())
}
