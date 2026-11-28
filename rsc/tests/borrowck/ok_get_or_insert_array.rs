//@ milestone: M3
//@ expect: accept
// Get-or-insert over a fixed table: the borrow returned on one path ends before the insert on the other.
struct Table {
    keys: [i32; 4],
    vals: [i32; 4],
    len: usize,
}

fn find(t: &Table, k: i32) -> Option<usize> {
    let mut i = 0;
    while i < t.len {
        if t.keys[i] == k {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn get_or_insert(t: &mut Table, k: i32) -> &mut i32 {
    let i = match find(t, k) {
        Some(i) => i,
        None => {
            let n = t.len;
            t.keys[n] = k;
            t.vals[n] = 0;
            t.len += 1;
            n
        }
    };
    &mut t.vals[i]
}

fn main() {
    let mut t = Table { keys: [0; 4], vals: [0; 4], len: 0 };
    *get_or_insert(&mut t, 7) += 1;
    *get_or_insert(&mut t, 7) += 1;
    *get_or_insert(&mut t, 9) += 5;
    println!("{} {} {}", t.len, t.vals[0], t.vals[1]);
}
