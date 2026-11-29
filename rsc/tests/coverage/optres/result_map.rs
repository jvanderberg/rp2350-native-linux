//@ rank: 2
//@ item: Result::map, map_err, and_then, ok(), err()
//@ src: RBE 18.4
fn parse(s: &str) -> Result<i32, String> {
    s.parse::<i32>().map_err(|e| format!("bad input {s:?}: {e}"))
}
fn main() {
    println!("{:?} {:?}", parse("4").map(|x| x * 2), parse("q"));
    println!("{:?}", parse("10").and_then(|x| if x > 5 { Ok(x) } else { Err("small".into()) }));
    println!("{:?} {:?}", parse("1").ok(), parse("z").ok());
    println!("{:?}", parse("z").err());
}
