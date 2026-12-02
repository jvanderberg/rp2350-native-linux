//@ rank: 2
//@ item: to_uppercase, to_lowercase
//@ src: std
fn main() {
    let s = "Hello, Wörld!";
    println!("{} {}", s.to_uppercase(), s.to_lowercase());
    let st = String::from("ß");
    println!("{}", st.to_uppercase());
    // final sigma, and a lowercase that expands to two chars (G65's acceptance test)
    println!("{} {}", "ΟΔΟΣ ΣΑΣ".to_lowercase(), "Σ".to_lowercase());
    let i = "İ".to_lowercase();
    println!("{} {}", i.chars().count(), "ǅ".to_uppercase());
}
