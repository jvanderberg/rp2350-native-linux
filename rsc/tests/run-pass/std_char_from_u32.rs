//@ milestone: M6
//@ std-lite: oracle-only
// G41: char::from_u32 (the primitive's associated fn, no `use`).
fn main() {
    let mut s = String::new();
    for &i in [0x48u32, 0x69, 0xD800, 0x1F600, 0x110000, 0x21].iter() {
        match char::from_u32(i) {
            Some(c) => s.push(c),
            None => s.push('?'),
        }
    }
    println!("{} {:?} {:?}", s, char::from_u32(0xDFFF), char::from_u32(0x10FFFF));
    let shifted: String = "HAL".chars().map(|c| char::from_u32(c as u32 + 1).unwrap()).collect();
    println!("{}", shifted);
}
