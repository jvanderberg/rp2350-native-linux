//@ milestone: M6
// G203 (B's b-slice-eq-array): &[T] == [U; N] and [T] == [U; N] reach G197's
// std impls (were E0308 in compare)
fn e1() { let v = vec![1, 2, 3]; let sl = &v[..]; let a = sl == [1, 2, 3]; println!("{}", a); }
fn e2() { let v = vec![1, 2, 3]; let sl: &[i32] = &v[..]; let a = sl == [1, 2, 3]; println!("{}", a); }
fn e3() { let v = vec![1i32, 2, 3]; let sl = &v[..]; let a = sl == [1i32, 2, 3]; println!("{}", a); }
fn e4() { let v = vec![1, 2, 3]; let a = &v[..2] == [1, 2]; let b = v[..2] == [1, 2]; println!("{} {}", a, b); }
fn e5() { let v = vec![1, 2, 3]; let arr = [1, 2, 3]; let sl = &v[..]; println!("{}", sl == arr); }
fn e6() { let v = vec![1u8, 2, 3]; let sl = &v[..]; println!("{} {} {}", sl != [1, 2, 4], v[1..] == [2], sl == [1, 2]); }
fn main() { e1(); e2(); e3(); e4(); e5(); e6(); }
