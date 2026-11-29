struct S1 {
}
fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
const C1: [u8; 40] = [67u8; 40];
impl S1 {
    const K4: i16 = 40;
}
fn main() {
    {
        println!("main it {:?}", (0b1u32..8u32).map(|x31| { println!("main fx {:?}", x31); x31 }).map(|x32: u32| std::cmp::min((92u8 / ((0x25u8 / (C1[(S1::K4 as usize) % 40] | 1)) | 1)), (((C1[31] & 127) + (C1[(S1::K4 as usize) % 40] & 127)) / ((C1[(S1::K4 as usize) % 40] & C1[16]) | 1)))).zip((10u32..13u32)).map(|(x33, x34): (u8, u32)| (match x33 { 0..0x5 => x34, p35 => x34 })).nth(5));
    }
}
