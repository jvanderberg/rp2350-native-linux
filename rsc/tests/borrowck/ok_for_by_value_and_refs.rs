//@ milestone: M6
//@ expect: accept
// `for` over a Vec by value, `&v`, `&mut v`, `.iter()` and `.iter_mut()`,
// with the collection used again after the loop and mutation in the body
// (none of these may be rejected).

struct P { x: i32, name: String }

fn by_value(v: Vec<String>) -> usize {
    let mut n = 0;
    for s in v {
        n += s.len();
        drop(s);
    }
    n
}

fn by_ref(v: &Vec<String>) -> usize {
    let mut n = 0;
    for s in v {
        n += s.len();
    }
    for s in v.iter() {
        n += s.len();
    }
    n + v.len()
}

fn by_mut(v: &mut Vec<i32>) {
    for x in v.iter_mut() {
        *x += 1;
    }
    for x in &mut *v {
        *x *= 2;
    }
    v.push(0);
    for x in v {
        *x -= 1;
    }
}

fn fields(ps: &mut [P]) -> i32 {
    let mut t = 0;
    for p in ps.iter_mut() {
        p.x += 1;
        p.name.push('!');
        let r = &mut p.x;
        *r += t;
        t += p.x;
    }
    for p in ps.iter() {
        t += p.name.len() as i32;
    }
    t
}

fn local_vec() -> i32 {
    let mut v = vec![1, 2, 3];
    for x in &v {
        print!("{} ", x);
    }
    v.push(4);
    for x in &mut v {
        *x += 10;
    }
    let mut s = 0;
    for x in v.iter() {
        s += *x;
    }
    v.clear();
    for x in v {
        s += x;
    }
    s
}

fn collect_refs(v: &[String]) -> Vec<&String> {
    let mut out = Vec::new();
    for s in v {
        if s.len() > 1 {
            out.push(s);
        }
    }
    out
}

fn nested(m: &mut Vec<Vec<i32>>) {
    for row in m.iter_mut() {
        for x in row.iter_mut() {
            *x += 1;
        }
        row.push(0);
    }
    m.push(Vec::new());
}

fn ranges(v: &mut [i32]) {
    for i in 0..v.len() {
        v[i] += 1;
        let r = &mut v[i];
        *r *= 2;
    }
    let n = v.len();
    for i in (0..n).rev() {
        if i + 1 < n {
            v[i] += v[i + 1];
        }
    }
}

fn main() {
    let v = vec![String::from("a"), String::from("bb")];
    println!("{}", by_ref(&v));
    println!("{}", collect_refs(&v).len());
    println!("{}", by_value(v));
    let mut w = vec![1, 2];
    by_mut(&mut w);
    println!("{:?}", w);
    let mut ps = vec![P { x: 1, name: String::from("p") }];
    println!("{}", fields(&mut ps));
    println!("{}", local_vec());
    let mut m = vec![vec![1]];
    nested(&mut m);
    ranges(&mut w);
    println!("{:?} {:?}", m, w);
}
