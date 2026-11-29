//@ milestone: M6
//@ std-lite: oracle-only
// G40: str::matches and str::split_inclusive.
fn main() {
    let text = "the cat sat on the mat\nthe end\n";
    println!("{}", text.matches("the").count());
    let m: Vec<&str> = "a1b22c333".matches('2').collect();
    println!("{:?}", m);
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    println!("{:?}", lines);
    let back: Vec<&str> = "x,y,,z,".split_inclusive(',').rev().collect();
    println!("{:?}", back);
    let words: Vec<&str> = "one two  three".split_inclusive(" ").collect();
    println!("{:?} {:?}", words, "".split_inclusive('a').collect::<Vec<_>>());
    let e: Vec<&str> = "ab".matches("").collect();
    let r: Vec<&str> = "banana".matches('a').rev().collect();
    println!("{:?} {:?} {:?}", e, r, "aaaa".matches("aa").collect::<Vec<_>>());
}
