//@ rank: 3
//@ item: c.to_string(), String::from(c), c.is_uppercase()
//@ src: std
fn main() {
    let c = 'é';
    let s = c.to_string();
    let t = String::from(c);
    println!("{s} {t} {}", s.len());
    println!("{} {} {:?}", 'A'.is_uppercase(), 'a'.is_lowercase(), 'ß'.to_uppercase().collect::<String>());
    let mut u = String::new();
    u.push(c);
    u.push_str(&'x'.to_string());
    println!("{u}");
}
