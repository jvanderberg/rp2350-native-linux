//@ rank: 1
//@ item: contains, starts_with, ends_with, find, rfind
//@ src: std
fn main() {
    let s = "hello world, hello rust";
    println!("{} {}", s.contains("world"), s.contains('z'));
    println!("{} {}", s.starts_with("hello"), s.ends_with("rust"));
    println!("{:?} {:?} {:?}", s.find("hello"), s.rfind("hello"), s.find('z'));
    println!("{:?}", s.find(char::is_whitespace));
}
