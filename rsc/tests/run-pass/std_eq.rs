//@ milestone: M5
// Eq for Vec<T: Eq> and Box<T: Eq>: through a `T: Eq` bound, and a
// derive(PartialEq, Eq) over them (its Eq requirement is checked where the
// type is defined).
#[derive(PartialEq, Eq)]
struct Rec {
    tags: Vec<u8>,
    inner: Box<i32>,
    names: Vec<String>,
}

fn same<T: Eq>(a: &T, b: &T) -> bool {
    a == b
}

fn main() {
    let a = vec![1u8, 2, 3];
    let b = vec![1u8, 2, 3];
    let c = vec![1u8, 2];
    println!("{} {}", same(&a, &b), same(&a, &c));
    println!("{} {}", same(&Box::new(7), &Box::new(7)), same(&Box::new(vec![1u8]), &Box::new(vec![2u8])));
    let r1 = Rec { tags: a, inner: Box::new(1), names: vec![String::from("x")] };
    let r2 = Rec { tags: b, inner: Box::new(1), names: vec![String::from("x")] };
    let r3 = Rec { tags: c, inner: Box::new(1), names: vec![String::from("y")] };
    println!("{} {}", same(&r1, &r2), r1 == r3);
    let nested: Vec<Vec<()>> = vec![vec![(), ()], vec![]];
    println!("{}", same(&nested, &vec![vec![(), ()], vec![]]));
}
