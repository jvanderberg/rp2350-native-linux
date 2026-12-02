//@ milestone: M6
// G57: values of enums laid out in a niche: built, matched, moved,
// stored in statics and nested.
use std::rc::Rc;

#[derive(Debug)]
enum Three {
    A(bool),
    B,
    C,
}

#[derive(Debug)]
enum Mid {
    B,
    A(&'static u8),
    C,
}

static SEVEN: u8 = 7;
static SOME: Option<&u8> = Some(&SEVEN);
static NONE: Option<&u8> = None;
static FLAG: Option<bool> = Some(false);
static NOFLAG: Option<bool> = None;

fn pick(i: u32) -> Three {
    match i % 4 {
        0 => Three::A(true),
        1 => Three::A(false),
        2 => Three::B,
        _ => Three::C,
    }
}

fn mid(i: u32) -> Mid {
    match i % 3 {
        0 => Mid::B,
        1 => Mid::A(&SEVEN),
        _ => Mid::C,
    }
}

fn first_even(v: &[u32]) -> Option<&u32> {
    v.iter().find(|x| **x % 2 == 0)
}

fn nest(i: u32) -> Option<Option<char>> {
    match i % 3 {
        0 => None,
        1 => Some(None),
        _ => Some(Some('z')),
    }
}

fn main() {
    let v = alloc_list();
    let mut sum = 0;
    let mut it = v.iter();
    while let Some(x) = it.next() {
        sum += *x;
    }
    println!("sum {}", sum);
    println!("{:?} {:?}", first_even(&v), first_even(&[1, 3]));
    println!("{:?} {:?} {:?} {:?}", SOME, NONE, FLAG, NOFLAG);
    for i in 0..4 {
        print!("{:?} ", pick(i));
    }
    println!();
    for i in 0..3 {
        print!("{:?} ", mid(i));
    }
    println!();
    for i in 0..3 {
        print!("{:?} ", nest(i));
    }
    println!();
    let mut b: Option<Box<i32>> = None;
    println!("{:?}", b);
    b = Some(Box::new(41));
    if let Some(x) = b.as_mut() {
        **x += 1;
    }
    println!("{:?}", b);
    let t = b.take();
    println!("{:?}", t);
    println!("{:?}", b.is_none());
    let mut s: Option<String> = Some(String::from("niche"));
    s.as_mut().unwrap().push('!');
    let t = s.take();
    println!("{:?} {:?}", s, t);
    let mut vs: Vec<Option<Vec<u8>>> = Vec::new();
    for i in 0..4u8 {
        vs.push(if i % 2 == 0 { Some(vec![i; i as usize]) } else { None });
    }
    println!("{:?}", vs);
    let r = Some(Rc::new(5u32));
    let r2 = r.clone();
    println!("{:?} {:?} {}", r, r2, Rc::strong_count(r.as_ref().unwrap()));
    let cs: Vec<Option<char>> = "a\u{10ffff}".chars().map(Some).chain([None]).collect();
    println!("{:?}", cs);
    let bs = [Some(true), Some(false), None];
    let n = bs.iter().filter(|b| b.unwrap_or(true)).count();
    println!("{:?} {}", bs, n);
    let o: Option<Option<bool>> = Some(None);
    match o {
        Some(Some(b)) => println!("bool {}", b),
        Some(None) => println!("inner none"),
        None => println!("none"),
    }
    let rs: Result<u8, Box<i32>> = Err(Box::new(3));
    println!("{:?} {:?}", rs, Ok::<u8, Box<i32>>(9));
}

fn alloc_list() -> Vec<u32> {
    (1..=10).collect()
}
