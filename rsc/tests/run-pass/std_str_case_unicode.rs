//@ milestone: M6
//@ std-lite: oracle-only
// G65: full Unicode case mapping: expansions (ß to SS), the final sigma,
// Turkish İ, titlecase digraphs, and char's ToLowercase/ToUppercase.
fn main() {
    println!("{} {}", "straße".to_uppercase(), "ÉCOLE Ünïcödé".to_lowercase());
    println!("{} {}", "ΌΣΟΣ".to_lowercase(), "ΣΑΣ Σ ΑΣ.".to_lowercase());
    println!("{} {}", "İstanbul".to_lowercase().len(), "ǅungla ﬁx ŉ".to_uppercase());
    let up: String = 'ß'.to_uppercase().collect();
    let lo = 'Σ'.to_lowercase();
    println!("{} {} {} {}", up, lo, 'İ'.to_lowercase().len(), 'ﬃ'.to_uppercase().rev().collect::<String>());
    let mut words: Vec<String> = "Zebra apple Äpfel ΩMEGA".split(' ').map(|w| w.to_lowercase()).collect();
    words.sort();
    println!("{:?} {}", words, 'a'.to_uppercase());
}
