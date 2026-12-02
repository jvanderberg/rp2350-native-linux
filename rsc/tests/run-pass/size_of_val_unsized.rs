//@ milestone: M6
// G237: size_of_val / align_of_val of str, slices and G234 tail structs, direct and through a generic T: ?Sized.
struct Hdr { n: u8, data: [u8] }
struct W { n: u32, data: [u16] }
struct Path { inner: str }
fn generic<T: ?Sized>(v: &T) -> (usize, usize) {
    (core::mem::size_of_val(v), core::mem::align_of_val(v))
}
fn main() {
    let w = [1u8, 9, 8, 7, 6];
    let h: &Hdr = unsafe { &*(&w[..3] as *const [u8] as *const Hdr) };
    println!("{} {} {} {}", h.n, h.data.len(), core::mem::size_of_val(h), core::mem::align_of_val(h));
    let s = "hello";
    println!("{} {}", core::mem::size_of_val(s), core::mem::align_of_val(s));
    let b = [5u32, 6, 7];
    let x: &W = unsafe { &*(std::slice::from_raw_parts(b.as_ptr() as *const u16, 2) as *const [u16] as *const W) };
    println!("{} {} {} {}", x.n, x.data.len(), core::mem::size_of_val(x), core::mem::align_of_val(x));
    let p: &Path = unsafe { &*("abc" as *const str as *const Path) };
    println!("{} {} {:?}", std::mem::size_of_val(p), std::mem::align_of_val(p), generic(p));
    let v = vec![1u64, 2, 3];
    println!("{:?} {:?} {:?}", generic(&v[..]), generic(&v), generic(&7u16));
    println!("{:?} {:?} {:?}", generic("héllo"), generic(h), generic(x));
    println!("{} {}", std::mem::size_of_val(&3u8), std::mem::size_of_val(&[0u32; 5]));
}
