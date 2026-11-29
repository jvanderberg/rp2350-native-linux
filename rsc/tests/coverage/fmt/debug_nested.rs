//@ rank: 1
//@ item: {:?} of Option, tuples, nested Vecs, &str with escapes
//@ src: RBE 1.2.1
fn main() {
    let a: Option<i32> = Some(3);
    let b: Option<&str> = None;
    let r: Result<u8, String> = Err("e".into());
    let t = (1, "two", [3.0, 4.5], ('x', ()));
    println!("{:?} {:?} {:?}", a, b, r);
    println!("{:?}", t);
    println!("{:?}", vec![Some(vec![1]), None]);
    println!("{:?}", "tab\there \"quoted\" \\ é \u{7}");
    println!("{:?}", '\'');
}
