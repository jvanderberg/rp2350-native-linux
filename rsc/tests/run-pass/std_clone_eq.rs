//@ milestone: M5
// std-lite's PartialEq impls with Clone: String with String, str and &str
// (both ways), Vec<T: PartialEq> (lengths, then elements), Box<T:
// PartialEq>; Eq for String; derive(PartialEq) over them; a clone equals
// its original until one changes. (Each `==`'s right side is a named
// value: rsc moves the left side of `x == <temporary>` for now, E0382.)

#[derive(Clone, PartialEq, Debug)]
struct Rec {
    name: String,
    nums: Vec<i32>,
    tag: Option<Box<String>>,
}

fn same<T: Eq>(a: &T, b: &T) -> bool {
    a == b
}

fn strings() {
    let a = String::from("abc");
    let b = a.clone();
    let c = String::from("abd");
    println!("{} {} {} {}", a == b, a != b, a == c, a != c);
    let t: &str = "abc";
    println!("{} {} {} {}", a == "abc", "abc" == a, a == t, t == a);
    println!("{} {}", a == *t, *t == a);
    println!("{} {}", a == "ab", String::new() == "");
    println!("{} {}", same(&a, &b), same(&a, &c));
}

fn vecs() {
    let v = vec![1, 2, 3];
    let w = v.clone();
    println!("{} {}", v == w, v != w);
    let (short, other) = (vec![1, 2], vec![1, 2, 4]);
    println!("{} {}", v == short, v == other);
    let e: Vec<i32> = Vec::new();
    let e2: Vec<i32> = Vec::new();
    println!("{} {}", e == e2, e == v);
    let s = vec![String::from("x"), String::from("y")];
    let mut s2 = s.clone();
    println!("{}", s == s2);
    s2[1].push('!');
    println!("{}", s == s2);
    let m = vec![vec![0u8; 2]; 2];
    let mut m2 = m.clone();
    println!("{}", m == m2);
    m2[1][0] = 9;
    println!("{} {:?}", m == m2, m2);
    let o = vec![Some(String::from("p")), None];
    let o2 = o.clone();
    println!("{}", o == o2);
}

fn boxes() {
    let b = Box::new(5);
    let (five, six) = (Box::new(5), Box::new(6));
    println!("{} {}", b == five, b == six);
    let s = Box::new(String::from("q"));
    let s2 = s.clone();
    println!("{}", s == s2);
    let v = Box::new(vec![1, 2]);
    let (same_v, rev) = (Box::new(vec![1, 2]), Box::new(vec![2, 1]));
    println!("{} {}", v == same_v, v != rev);
}

fn derived() {
    let r = Rec { name: String::from("r"), nums: vec![1, 2], tag: Some(Box::new(String::from("t"))) };
    let mut r2 = r.clone();
    println!("{}", r == r2);
    r2.nums.push(3);
    println!("{}", r == r2);
    let mut r3 = r.clone();
    r3.tag = None;
    println!("{} {:?}", r == r3, r3);
    let ok: Result<String, Vec<u8>> = Ok(String::from("ok"));
    let (ok2, err): (Result<String, Vec<u8>>, Result<String, Vec<u8>>) = (Ok(String::from("ok")), Err(vec![1]));
    println!("{} {}", ok == ok2, ok == err);
}

fn main() {
    strings();
    vecs();
    boxes();
    derived();
}
