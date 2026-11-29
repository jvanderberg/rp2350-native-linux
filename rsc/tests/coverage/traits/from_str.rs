//@ rank: 2
//@ item: impl FromStr, then .parse::<MyType>()
//@ src: RBE 6.3
use std::str::FromStr;
#[derive(Debug)]
struct Rgb(u8, u8, u8);
impl FromStr for Rgb {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 3 { return Err(format!("need 3 parts, got {}", parts.len())); }
        let p = |i: usize| parts[i].trim().parse::<u8>().map_err(|e| e.to_string());
        Ok(Rgb(p(0)?, p(1)?, p(2)?))
    }
}
fn main() {
    println!("{:?}", "1, 2, 3".parse::<Rgb>());
    println!("{:?}", Rgb::from_str("1,2"));
    let c: Result<Rgb, _> = "1,2,999".parse();
    println!("{:?}", c);
}
