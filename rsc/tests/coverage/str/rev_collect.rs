//@ rank: 2
//@ item: chars().rev().collect::<String>()
//@ src: std
fn main() {
    let s = "hello";
    let r: String = s.chars().rev().collect();
    println!("{r}");
    let is_pal = |w: &str| w.chars().eq(w.chars().rev());
    println!("{} {}", is_pal("racecar"), is_pal("rust"));
}
