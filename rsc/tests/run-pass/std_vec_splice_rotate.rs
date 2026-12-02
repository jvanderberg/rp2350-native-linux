//@ milestone: M6
//@ std-lite: oracle-only
// G166: rotate_left/rotate_right (slices and Vecs, the edges), shrink_to_fit
// and shrink_to (exact capacities), splice (alloc's fill steps: the gap,
// then the replacement's size_hint lower bound, then the rest collected;
// an empty tail; a dropped-unconsumed Splice; the replacement's items
// pulled only on drop); G160: [[T; N]].concat(); G165: split_terminator
// and match_indices.
struct Loud(i32);
impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let mut v = vec![1, 2, 3, 4, 5];
    v.rotate_left(2);
    println!("{:?}", v);
    v.rotate_right(1);
    println!("{:?}", v);
    v.rotate_left(0);
    v.rotate_right(5);
    let mut a = [1u8, 2, 3];
    a.rotate_left(3);
    a[..2].rotate_right(1);
    println!("{:?} {:?}", v, a);
    let mut e: Vec<i32> = Vec::new();
    e.rotate_left(0);

    let mut c: Vec<i32> = Vec::with_capacity(10);
    c.extend([1, 2, 3]);
    c.shrink_to(5);
    println!("{} {}", c.len(), c.capacity());
    c.shrink_to(1);
    println!("{}", c.capacity());
    c.reserve(20);
    c.shrink_to_fit();
    println!("{} {:?}", c.capacity(), c);
    c.clear();
    c.shrink_to_fit();
    c.push(9);
    println!("{} {:?}", c.capacity(), c);

    let mut w = vec![1, 2, 3, 4];
    let removed: Vec<i32> = w.splice(1..3, [7, 8, 9]).collect();
    println!("{:?} {:?} {}", w, removed, w.capacity());
    let mut t = vec![1, 2, 3];
    let r2: Vec<i32> = t.splice(1.., vec![5, 6, 7, 8]).collect();
    println!("{:?} {:?} {}", t, r2, t.capacity());
    let mut f = vec![0; 4];
    f.splice(..1, (10..20).filter(|x| x % 3 == 0));
    println!("{:?} {}", f, f.capacity());
    let mut g = vec![1, 2, 3, 4, 5];
    g.splice(1..4, []);
    println!("{:?} {}", g, g.capacity());
    let mut l = vec![Loud(1), Loud(2), Loud(3)];
    {
        let mut s = l.splice(0..2, (5..7).map(|i| {
            println!("make {}", i);
            Loud(i)
        }));
        let first = s.next().map(|x| x.0);
        println!("first {:?}", first);
    }
    println!("{:?}", l.iter().map(|x| x.0).collect::<Vec<_>>());

    let grid = [[1, 2], [3, 4]];
    let flat: Vec<i32> = grid.concat();
    let none: [[u8; 3]; 0] = [];
    println!("{:?} {} {:?}", flat, flat.capacity(), none.concat());

    let s = "abcabcab";
    println!("{}", s.matches("ab").count());
    let p: Vec<&str> = "a;b;c;".split_terminator(';').collect();
    let q: Vec<&str> = "a;;b".split_terminator(';').collect();
    let r: Vec<&str> = ";".split_terminator(';').collect();
    let z: Vec<&str> = "".split_terminator(',').collect();
    println!("{:?} {:?} {:?} {:?}", p, q, r, z);
    let back: Vec<&str> = "x.y.".split_terminator('.').rev().collect();
    println!("{:?}", back);
    let mi: Vec<(usize, &str)> = s.match_indices("ca").collect();
    let mc: Vec<(usize, &str)> = "a1b22".match_indices(|c: char| c.is_ascii_digit()).collect();
    println!("{:?} {:?}", mi, mc);
}
