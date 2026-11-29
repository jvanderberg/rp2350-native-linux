//@ rank: 4
//@ item: unsafe fn and an unsafe block
//@ src: Book 19.1
unsafe fn dangerous(x: *const u8) -> u8 {
    *x
}
fn split_first_half(v: &mut [i32]) -> (&mut [i32], &mut [i32]) {
    let mid = v.len() / 2;
    let p = v.as_mut_ptr();
    unsafe { (std::slice::from_raw_parts_mut(p, mid), std::slice::from_raw_parts_mut(p.add(mid), v.len() - mid)) }
}
fn main() {
    let b = 7u8;
    println!("{}", unsafe { dangerous(&b) });
    let mut v = vec![1, 2, 3, 4];
    let (a, c) = split_first_half(&mut v);
    a[0] = 9;
    c[0] = 8;
    println!("{:?}", v);
}
