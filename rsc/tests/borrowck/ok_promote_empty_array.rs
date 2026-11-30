//@ milestone: M6
//@ expect: accept
// G45: `&[]` at `[T; 0]` promotes whatever T (no drop glue), and so does
// rustc's special case `&mut []`.

fn e<'a, T>() -> &'a [T] { &[] }
fn m<'a, T>() -> &'a mut [T] { &mut [] }
fn s() -> &'static [String] { &[] }
fn ms() -> &'static mut [i32] { &mut [] }

struct Buf<'a> { data: &'a mut [u8] }

fn empty_buf<'a>() -> Buf<'a> { Buf { data: &mut [] } }

fn first_or_empty<'a>(v: &'a [String]) -> &'a [String] {
    if v.is_empty() { &[] } else { &v[..1] }
}

fn main() {
    let a: &[i32] = e();
    let b: &mut [u8] = m();
    println!("{} {} {} {}", a.len(), b.len(), s().len(), ms().len());
    println!("{} {}", empty_buf().data.len(), first_or_empty(&[]).len());
}
