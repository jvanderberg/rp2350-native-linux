//@ rank: 2
//@ item: {:#?} of nested structs and Vecs
//@ src: Book 5.2
#[derive(Debug)]
struct Inner { a: i32, b: Vec<u8> }
#[derive(Debug)]
struct Outer { name: &'static str, inner: Inner, t: (i32, i32), e: Vec<i32> }
fn main() {
    let o = Outer { name: "o", inner: Inner { a: 1, b: vec![1, 2] }, t: (3, 4), e: vec![] };
    println!("{:#?}", o);
    println!("{:#?}", Some((1, "x")));
}
