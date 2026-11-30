//@ milestone: M6
// real_gap_G37: acceptance test for G37 (worker P's P5): the ASCII methods
// on u8 (classification, case mapping, eq_ignore_ascii_case, make_ascii_*),
// checked over all 256 byte values against char's methods, plus the [u8]
// forms programs use with them. Hit by 4 of the 27 ports. std only.
fn class(b: u8) -> String {
    let mut s = String::new();
    for (flag, c) in [
        (b.is_ascii(), 'A'),
        (b.is_ascii_alphabetic(), 'a'),
        (b.is_ascii_uppercase(), 'U'),
        (b.is_ascii_lowercase(), 'l'),
        (b.is_ascii_alphanumeric(), 'n'),
        (b.is_ascii_digit(), 'd'),
        (b.is_ascii_hexdigit(), 'x'),
        (b.is_ascii_punctuation(), 'p'),
        (b.is_ascii_graphic(), 'g'),
        (b.is_ascii_whitespace(), 'w'),
        (b.is_ascii_control(), 'c'),
    ] {
        s.push(if flag { c } else { '.' });
    }
    s
}

fn main() {
    for b in [b'A', b'z', b'5', b'f', b'G', b' ', b'\t', b'\n', b'\x0c', b'\x0b', b'!', b'~', 0u8, 127, 128, 200, 255] {
        println!("{:>3} {:?} {} up {:?} low {:?}", b, b as char, class(b), b.to_ascii_uppercase() as char, b.to_ascii_lowercase() as char);
    }

    // every byte agrees with char's ASCII methods
    let mut counts = [0usize; 11];
    let mut mismatches = 0;
    for b in 0..=255u8 {
        let c = b as char;
        let flags = [
            b.is_ascii_alphabetic() == c.is_ascii_alphabetic(),
            b.is_ascii_digit() == c.is_ascii_digit(),
            b.is_ascii_whitespace() == c.is_ascii_whitespace(),
            b.to_ascii_uppercase() as char == c.to_ascii_uppercase() || !b.is_ascii(),
        ];
        mismatches += flags.iter().filter(|&&f| !f).count();
        for (i, ch) in class(b).chars().enumerate() {
            if ch != '.' {
                counts[i] += 1;
            }
        }
    }
    println!("per class: {:?}, mismatches {}", counts, mismatches);

    println!("{} {} {}", b'a'.eq_ignore_ascii_case(&b'A'), b'a'.eq_ignore_ascii_case(&b'b'), 200u8.eq_ignore_ascii_case(&200));
    let mut m = b'q';
    m.make_ascii_uppercase();
    let mut n = b'Q';
    n.make_ascii_lowercase();
    println!("{} {}", m as char, n as char);

    // the shapes the ports use: a byte scanner
    let src = b"let x1 = 0xFF + 42; // done";
    let digits = src.iter().filter(|b| b.is_ascii_digit()).count();
    let mut idents: Vec<String> = Vec::new();
    let mut i = 0;
    while i < src.len() {
        if src[i].is_ascii_alphabetic() {
            let start = i;
            while i < src.len() && src[i].is_ascii_alphanumeric() {
                i += 1;
            }
            idents.push(String::from_utf8(src[start..i].to_vec()).unwrap());
        } else {
            i += 1;
        }
    }
    println!("{} digits, idents {:?}", digits, idents);

    // [u8] forms
    let word = b"HeLLo";
    println!("{} {} {:?}", word.is_ascii(), word.eq_ignore_ascii_case(b"hello"), String::from_utf8(word.to_ascii_lowercase()).unwrap());
    let mut buf = *b"MiXeD";
    buf.make_ascii_uppercase();
    println!("{:?}", std::str::from_utf8(&buf).unwrap());
    println!("{}", "é".as_bytes().is_ascii());
}
