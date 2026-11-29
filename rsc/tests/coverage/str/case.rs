//@ rank: 2
//@ item: to_uppercase, to_lowercase
//@ src: std
fn main() {
    let s = "Hello, Wörld!";
    println!("{} {}", s.to_uppercase(), s.to_lowercase());
    let st = String::from("ß");
    println!("{}", st.to_uppercase());
}
