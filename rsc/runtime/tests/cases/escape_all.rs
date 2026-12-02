// {:?} of every char, and of every char in a str, hashed per plane.
fn fnv(h: &mut u32, s: &str) { for b in s.bytes() { *h ^= b as u32; *h = h.wrapping_mul(16777619); } }
fn main() {
    for plane in 0u32..17 {
        let (mut hc, mut hs, mut esc) = (2166136261u32, 2166136261u32, 0);
        let mut block = String::new();
        for c in plane * 0x10000..(plane + 1) * 0x10000 {
            if let Some(ch) = char::from_u32(c) {
                let s = format!("{:?}", ch);
                if s.contains("\\u{") { esc += 1; }
                fnv(&mut hc, &s);
                block.push(ch);
            }
            if c % 64 == 63 { fnv(&mut hs, &format!("{:?}", block)); block.clear(); }
        }
        println!("plane {} char {:08x} str {:08x} escaped {}", plane, hc, hs, esc);
    }
}
