//@ milestone: M6
// 3.7's Option and Result methods.
fn parse(s: &str) -> Result<i32, String> {
    if s == "x" { Err(String::from("bad")) } else { Ok(s.len() as i32) }
}
fn main() {
    let a = Some(3);
    let n: Option<i32> = None;
    println!("{} {}", a.map_or(0, |x| x * 2), n.map_or(0, |x| x * 2));
    println!("{} {}", a.map_or_else(|| -1, |x| x + 1), n.map_or_else(|| -1, |x| x + 1));
    println!("{:?} {:?} {:?}", a.filter(|x| *x > 2), a.filter(|x| *x > 5), n.filter(|_| true));
    println!("{:?} {:?}", a.zip(Some('c')), a.zip(None::<u8>));
    println!("{} {} {}", a.is_some_and(|x| x == 3), a.is_some_and(|x| x == 4), n.is_some_and(|_| true));
    let mut g: Option<String> = None;
    g.get_or_insert_with(|| String::from("hi")).push('!');
    g.get_or_insert_with(|| String::from("no")).push('?');
    println!("{:?}", g);
    let mut it = a.iter();
    println!("{:?} {:?} {:?}", it.size_hint(), it.next(), it.next());
    println!("{:?} {}", n.iter().next_back(), g.iter().len());
    let v: Vec<&i32> = a.iter().chain(n.iter()).collect();
    println!("{:?}", v);

    let ok = parse("abc");
    let err = parse("x");
    println!("{} {} {} {}", ok.is_ok(), ok.is_err(), err.is_ok(), err.is_err());
    println!("{:?} {:?} {:?} {:?}", ok.clone().ok(), err.clone().ok(), ok.clone().err(), err.clone().err());
    println!("{} {}", ok.clone().unwrap_or(-1), err.clone().unwrap_or(-1));
    println!("{} {}", ok.clone().unwrap_or_else(|e| e.len() as i32 * 10), err.clone().unwrap_or_else(|e| e.len() as i32 * 10));
    println!("{} {}", ok.clone().unwrap_or_default(), err.clone().unwrap_or_default());
    println!("{:?} {:?}", ok.clone().and_then(|x| if x > 2 { Ok(x * 100) } else { Err(String::from("small")) }), err.clone().and_then(|x| Ok::<i32, String>(x)));
    println!("{:?} {:?}", ok.clone().or_else(|_| Err::<i32, usize>(0)), err.clone().or_else(|e| if e == "bad" { Ok::<i32, usize>(7) } else { Err(1) }));
    println!("{} {}", ok.clone().map_or(0, |x| x + 1), err.clone().map_or(0, |x| x + 1));
    println!("{} {}", err.clone().unwrap_err(), err.clone().expect_err("ok?"));
    println!("{:?} {:?} {}", ok.iter().next(), err.iter().next(), ok.iter().len());
}
