//@ milestone: M6
//@ expect: accept
// `break` and `continue` holding borrows out of a `for` (the borrow
// must end where its last use does, on every exit edge).

fn find<'a>(v: &'a [String], k: &str) -> Option<&'a String> {
    let mut hit = None;
    for s in v {
        if s.as_str() == k {
            hit = Some(s);
            break;
        }
    }
    hit
}

fn find_mut(v: &mut Vec<i32>, k: i32) -> Option<&mut i32> {
    for x in v.iter_mut() {
        if *x == k {
            return Some(x);
        }
    }
    None
}

fn first_big(v: &mut Vec<i32>) -> i32 {
    let mut keep = 0;
    for x in v.iter() {
        if *x < 0 {
            continue;
        }
        let r = x;
        if *r > 10 {
            keep = *r;
            break;
        }
    }
    v.push(keep);
    keep
}

fn break_then_mutate(v: &mut Vec<String>) {
    let mut found: Option<&String> = None;
    for s in v.iter() {
        if s.len() > 2 {
            found = Some(s);
            break;
        }
    }
    let n = match found { Some(s) => s.len(), None => 0 };
    v.push(n.to_string());
}

fn mutate_and_continue(v: &mut Vec<i32>) {
    for x in v.iter_mut() {
        if *x == 0 {
            continue;
        }
        let r = &mut *x;
        *r += 1;
        if *r > 5 {
            break;
        }
        *x += 1;
    }
    v.push(1);
}

fn labeled(m: &mut Vec<Vec<i32>>) -> i32 {
    let mut t = 0;
    'outer: for row in m.iter_mut() {
        for x in row.iter_mut() {
            if *x < 0 {
                continue 'outer;
            }
            if *x > 100 {
                break 'outer;
            }
            *x += 1;
            t += *x;
        }
        row.push(t);
    }
    m.push(Vec::new());
    t
}

fn loop_reassign(v: &mut Vec<i32>) {
    let mut cur: &mut i32 = &mut 0;
    let mut spare = 0;
    for x in v.iter_mut() {
        if *x > 1 {
            cur = x;
            break;
        }
    }
    *cur += 1;
    cur = &mut spare;
    *cur += 1;
    v.push(spare);
}

fn main() {
    let v = vec![String::from("a"), String::from("bb")];
    println!("{:?}", find(&v, "bb"));
    let mut w = vec![1, 20, 3];
    if let Some(x) = find_mut(&mut w, 20) {
        *x += 1;
    }
    println!("{}", first_big(&mut w));
    let mut s = vec![String::from("abc")];
    break_then_mutate(&mut s);
    mutate_and_continue(&mut w);
    let mut m = vec![vec![1, -1], vec![2]];
    println!("{}", labeled(&mut m));
    loop_reassign(&mut w);
    println!("{:?} {:?} {:?}", w, s, m);
}
