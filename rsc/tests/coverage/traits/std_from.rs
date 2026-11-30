//@ rank: 2
//@ item: std's From: String::from, i64::from(i32), f64::from(i32), u32::from(char), .into()
//@ src: std
fn main() {
    let s = String::from("x");
    let a = i64::from(7i32);
    let b = f64::from(3i32);
    let c = u32::from('A');
    let d: u64 = 5u8.into();
    let e: String = 'c'.into();
    let f: Vec<u8> = "hi".into();
    let g: Box<str> = "boxed".into();
    let h: Option<i32> = 4.into();
    let i = char::from(66u8);
    println!("{s} {a} {b} {c} {d} {e} {:?} {g} {:?} {i}", f, h);
}
