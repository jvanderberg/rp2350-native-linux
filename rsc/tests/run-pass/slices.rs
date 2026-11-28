//@ milestone: M2
fn max(s: &[i32]) -> i32 {
    let mut m = s[0];
    for i in 1..s.len() {
        if s[i] > m {
            m = s[i];
        }
    }
    m
}

fn bsearch(s: &[i32], x: i32) -> i32 {
    let mut lo = 0;
    let mut hi = s.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if s[mid] == x {
            return mid as i32;
        } else if s[mid] < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    -1
}

fn zero_tail(s: &mut [i32], from: usize) {
    for i in from..s.len() {
        s[i] = 0;
    }
}

fn main() {
    let a = [5, 8, 13, 21, 34, 55, 89];
    println!("{} {}", max(&a), max(&a[..3]));
    let mid = &a[2..5];
    println!("{} {} {}", mid.len(), mid[0], mid[mid.len() - 1]);
    let inner = &mid[1..];
    println!("{} {}", inner.len(), inner[0]);
    println!("{} {}", a[..].len(), a[4..].len());
    let none = &a[3..3];
    println!("{} {}", none.len(), none.is_empty());
    println!("{} {} {}", bsearch(&a, 21), bsearch(&a, 89), bsearch(&a, 4));
    let mut b = [1, 2, 3, 4, 5, 6];
    zero_tail(&mut b[1..5], 2);
    println!("{} {} {} {} {} {}", b[0], b[1], b[2], b[3], b[4], b[5]);
}
