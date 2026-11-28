//@ milestone: M2
fn describe(s: &[i32]) -> i32 {
    match s {
        [] => 0,
        [x] => *x,
        [first, .., last] if first == last => 100,
        [first, rest @ .., last] => first * 10 + last + rest.len() as i32 * 1000,
    }
}

fn head_tail(s: &[u8]) -> (u8, usize) {
    match s {
        [h, t @ ..] => (*h, t.len()),
        [] => (0, 0),
    }
}

fn classify(v: &[bool]) -> &'static str {
    match v {
        [true, ..] => "starts true",
        [.., true] => "ends true",
        [false, false] => "two false",
        [_, _, _, ..] => "long",
        [_] | [] | [_, _] => "short",
    }
}

fn sum3(a: [i32; 3]) -> i32 {
    let [x, y, z] = a;
    x + y + z
}

fn main() {
    let v = [1, 2, 3, 4, 1];
    println!("{} {} {} {}", describe(&v), describe(&v[..1]), describe(&v[1..4]), describe(&v[..0]));
    println!("{:?} {:?}", head_tail(b"hello"), head_tail(b""));
    let bs = [[false, true], [false, false], [true, true]];
    for k in 0..3 {
        println!("{}", classify(&bs[k]));
    }
    println!("{} | {} | {}", classify(&[false, false, false]), classify(&[true]), classify(&[false]));
    println!("{}", sum3([4, 5, 6]));
    let grid = [[1, 2], [3, 4]];
    let [[a, _], [_, d]] = grid;
    match grid {
        [[1, x], [y, 4]] => println!("{} {} {}", a + d, x, y),
        _ => println!("no"),
    }
    let mut m = [10, 20, 30];
    if let [first, .., last] = &mut m {
        *first += 1;
        *last += 2;
    }
    let s: &mut [i32] = &mut m;
    if let [_, mid, ..] = s {
        *mid = 7;
    }
    println!("{:?}", m);
    let mut buf = [1u8, 2, 3, 4];
    if let [h, t @ ..] = &mut buf[..] {
        *h = 9;
        t[0] += 10;
        t[t.len() - 1] = 0;
    }
    let [p, mid @ .., q] = buf;
    println!("{:?} {} {:?} {}", buf, p, mid, q);
    let words = ["a", "bb", "ccc"];
    match &words[..] {
        [.., "ccc"] => println!("ends ccc"),
        _ => println!("other"),
    }
}
