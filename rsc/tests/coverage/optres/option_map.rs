//@ rank: 1
//@ item: Option::map, and_then
//@ src: RBE 18.3
fn main() {
    let a = Some(3);
    println!("{:?}", a.map(|x| x * 2));
    println!("{:?}", a.and_then(|x| if x > 2 { Some(x - 2) } else { None }));
    let name: Option<String> = Some("ann".into());
    println!("{:?}", name.as_ref().map(|s| s.len()));
    let n: Option<&str> = None;
    println!("{:?}", n.map(|s| s.to_uppercase()));
    let parsed = Some("5").and_then(|s| s.parse::<i32>().ok());
    println!("{:?}", parsed);
}
