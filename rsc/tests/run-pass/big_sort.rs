//@ milestone: M2
// Insertion sort, quicksort, heapsort and a merge with a buffer, checked
// against each other.
fn insertion(a: &mut [i32]) {
    for i in 1..a.len() {
        let x = a[i];
        let mut j = i;
        while j > 0 && a[j - 1] > x {
            a[j] = a[j - 1];
            j -= 1;
        }
        a[j] = x;
    }
}

fn swap(a: &mut [i32], i: usize, j: usize) {
    let t = a[i];
    a[i] = a[j];
    a[j] = t;
}

fn quicksort(a: &mut [i32]) {
    if a.len() <= 1 {
        return;
    }
    // Lomuto, with the middle element as the pivot
    let last = a.len() - 1;
    swap(a, a.len() / 2, last);
    let p = a[last];
    let mut store = 0;
    for i in 0..last {
        if a[i] < p {
            swap(a, i, store);
            store += 1;
        }
    }
    swap(a, store, last);
    quicksort(&mut a[..store]);
    quicksort(&mut a[store + 1..]);
}

fn sift_down(a: &mut [i32], mut root: usize, end: usize) {
    loop {
        let mut child = 2 * root + 1;
        if child >= end {
            return;
        }
        if child + 1 < end && a[child] < a[child + 1] {
            child += 1;
        }
        if a[root] >= a[child] {
            return;
        }
        swap(a, root, child);
        root = child;
    }
}

fn heapsort(a: &mut [i32]) {
    let n = a.len();
    let mut i = n / 2;
    while i > 0 {
        i -= 1;
        sift_down(a, i, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        swap(a, 0, end);
        sift_down(a, 0, end);
    }
}

fn merge_sort(a: &mut [i32], buf: &mut [i32]) {
    let n = a.len();
    if n <= 1 {
        return;
    }
    let mid = n / 2;
    merge_sort(&mut a[..mid], buf);
    merge_sort(&mut a[mid..], buf);
    let (mut i, mut j, mut k) = (0, mid, 0);
    while i < mid && j < n {
        if a[i] <= a[j] {
            buf[k] = a[i];
            i += 1;
        } else {
            buf[k] = a[j];
            j += 1;
        }
        k += 1;
    }
    while i < mid {
        buf[k] = a[i];
        i += 1;
        k += 1;
    }
    while j < n {
        buf[k] = a[j];
        j += 1;
        k += 1;
    }
    for t in 0..n {
        a[t] = buf[t];
    }
}

fn is_sorted(a: &[i32]) -> bool {
    for i in 1..a.len() {
        if a[i - 1] > a[i] {
            return false;
        }
    }
    true
}

fn same(a: &[i32], b: &[i32]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        if a[i] != b[i] {
            return false;
        }
    }
    true
}

const LEN: usize = 300;

fn main() {
    let mut seed: u32 = 2463534242;
    let mut data = [0i32; LEN];
    for i in 0..LEN {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        data[i] = (seed % 1000) as i32 - 500;
    }
    let mut a = data;
    let mut b = data;
    let mut c = data;
    let mut d = data;
    let mut buf = [0i32; LEN];
    insertion(&mut a);
    quicksort(&mut b);
    heapsort(&mut c);
    merge_sort(&mut d, &mut buf);
    println!("sorted: {} {} {} {}", is_sorted(&a), is_sorted(&b), is_sorted(&c), is_sorted(&d));
    println!("agree: {} {} {}", same(&a, &b), same(&a, &c), same(&a, &d));
    println!("min {} max {} median {}", a[0], a[LEN - 1], a[LEN / 2]);
    for i in 0..10 {
        print!("{} ", a[i * 30]);
    }
    println!();
    let mut small = [5, -1, 3, 3, 0];
    quicksort(&mut small);
    println!("{} {} {} {} {}", small[0], small[1], small[2], small[3], small[4]);
}
