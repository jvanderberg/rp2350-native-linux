//@ milestone: M6
// real_gap_G39: acceptance test for G39 (worker P's P3): `as_deref` and
// `as_deref_mut` on Option and Result: Option<String> -> Option<&str>,
// Option<Box<T>> -> Option<&T>, Option<Vec<T>> -> Option<&[T]>, and the
// Result forms. Hit by 4 of the 27 ports. std only.
struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

fn main() {
    let name: Option<String> = Some("ferris".to_string());
    let none: Option<String> = None;
    println!("{:?} {:?}", name.as_deref(), none.as_deref());
    match name.as_deref() {
        Some("ferris") => println!("matched a &str pattern"),
        _ => println!("no match"),
    }
    println!("{}", none.as_deref().unwrap_or("default"));

    let mut s: Option<String> = Some("abc".to_string());
    if let Some(t) = s.as_deref_mut() {
        println!("&mut str of len {}", t.len());
    }
    let mut w: Option<Vec<i32>> = Some(vec![5, 6, 7]);
    if let Some(t) = w.as_deref_mut() {
        t[0] = 50;
        t.swap(1, 2);
    }
    println!("{:?} {:?}", s, w);

    let list = Node { val: 1, next: Some(Box::new(Node { val: 2, next: Some(Box::new(Node { val: 3, next: None })) })) };
    let mut cur: Option<&Node> = Some(&list);
    let mut vals = Vec::new();
    while let Some(n) = cur {
        vals.push(n.val);
        cur = n.next.as_deref();
    }
    println!("{:?}", vals);

    let mut head = Some(Box::new(10));
    if let Some(x) = head.as_deref_mut() {
        *x += 5;
    }
    println!("{:?}", head.as_deref());

    let v: Option<Vec<u8>> = Some(vec![1, 2, 3]);
    let sl: Option<&[u8]> = v.as_deref();
    println!("{:?} {}", sl, sl.map_or(0, |s| s.len()));

    let ok: Result<String, i32> = Ok("fine".to_string());
    let err: Result<String, i32> = Err(7);
    println!("{:?} {:?}", ok.as_deref(), err.as_deref());
    println!("{}", ok.as_deref() == Ok("fine"));
    let mut r: Result<Vec<i32>, ()> = Ok(vec![3, 1, 2]);
    if let Ok(xs) = r.as_deref_mut() {
        xs.sort();
    }
    println!("{:?}", r);
}
