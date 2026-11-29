//@ milestone: M5
// Default for String and Vec<T> (so a derive(Default) over them works),
// and From<&str> for String (`"x".into()`, `String::from`).
#[derive(Default, Debug)]
struct Config {
    name: String,
    ports: Vec<u16>,
    retries: u8,
    tag: Option<String>,
}

fn make<T: Default>() -> T {
    T::default()
}

fn greet<S: Into<String>>(s: S) -> String {
    let mut g: String = s.into();
    g.push('!');
    g
}

fn main() {
    let c = Config::default();
    println!("{:?} {} {} {} {}", c, c.name.is_empty(), c.ports.len(), c.retries, c.tag.is_none());
    let mut v: Vec<u8> = make();
    v.push(3);
    let s: String = Default::default();
    println!("{:?} {:?} {}", v, s, make::<String>().len());
    let a: String = "abc".into();
    let b = String::from("def");
    let d: String = From::from("ghi");
    println!("{} {} {} {}", a, b, d, greet("hey"));
}
