//@ milestone: M6
//@ std-lite: oracle-only
// The float methods without libm (abs, min, max, floor, ceil, round, trunc,
// signum, powi, is_nan) and char's (is_digit, to_digit, from_digit, the
// Unicode properties, the is_ascii_* family, the ASCII case mappings,
// len_utf8).

fn main() {
    let f = -2.5f64;
    println!("{} {} {} {} {} {}", f.abs(), f.floor(), f.ceil(), f.round(), f.trunc(), f.signum());
    println!("{} {} {} {}", 1.5f32.round(), 2.0f64.powi(10), 2.0f64.powi(-2), 1.1f32.powi(3));
    println!("{} {} {} {}", f64::NAN.max(1.0), (0.1f64).min(-0.0), (-0.0f64).max(0.0), (0.0f64 / 0.0).is_nan());
    println!("{} {} {} {}", 3.7f32.floor(), (-0.2f64).ceil(), 0.5f64.round(), (-0.5f32).round());
    println!("{:?} {:?} {}", f64::NAN.signum().is_nan(), (-0.0f64).signum(), f64::floor(2.7));
    let c = 'é';
    println!("{} {} {} {} {}", c.is_alphabetic(), c.is_lowercase(), 'Σ'.is_uppercase(), '٣'.is_numeric(), c.len_utf8());
    println!("{} {} {} {}", '中'.is_alphabetic(), '中'.is_alphanumeric(), '½'.is_numeric(), '🦀'.len_utf8());
    println!("{:?} {:?} {:?} {}", '7'.to_digit(10), 'f'.to_digit(16), 'Z'.to_digit(36), 'x'.is_digit(16));
    println!("{:?} {:?} {:?}", char::from_digit(7, 10), char::from_digit(11, 16), char::from_digit(5, 4));
    println!("{} {} {} {}", 'q'.to_ascii_uppercase(), 'Q'.to_ascii_lowercase(), 'é'.to_ascii_uppercase(), '!'.is_ascii_punctuation());
    println!("{} {} {} {}", ' '.is_whitespace(), '\u{3000}'.is_whitespace(), '\x0b'.is_ascii_whitespace(), '\x7f'.is_ascii_control());
    let word = vec!['H', 'e', 'l', 'l', 'o', ',', ' ', 'W', 'ö', 'r', 'l', 'd', ' ', '4', '2'];
    let mut letters = 0;
    let mut digits = 0;
    let mut upper = String::new();
    let mut it = word.iter();
    while let Some(&ch) = it.next() {
        if ch.is_alphabetic() {
            letters += 1;
        }
        if ch.is_ascii_digit() {
            digits += ch.to_digit(10).unwrap();
        }
        upper.push(ch.to_ascii_uppercase());
    }
    println!("{} {} {}", letters, digits, upper);
}
