//@ milestone: M5
//@ std-lite: oracle-only
// &str and slice methods std-lite has (SliceExt, StrExt), by method
// syntax. Under rustc these reach core's inherent methods (and core's
// Option), so run.sh runs only the oracle; host/ext_check.rs tests
// std-lite's versions against core's.

fn main() {
    let s = "  Hello, wörld  ";
    let t = s.trim();
    println!("[{}] [{}] [{}]", t, s.trim_start(), s.trim_end());
    println!("{} {} {}", t.starts_with("Hell"), t.ends_with("ld"), t.ends_with("x"));
    println!("{:?} {:?} {:?}", t.find("o"), t.find("wö"), t.find("zz"));
    println!("{} {}", t.contains("lo, w"), t.contains("low"));
    println!("{} {}", t.is_char_boundary(9), t.is_char_boundary(10));
    println!("{}", "MiXeD".eq_ignore_ascii_case("mixed"));
    let up = "abc-é".to_ascii_uppercase();
    let low = "ABC-É".to_ascii_lowercase();
    println!("{} {}", up.as_str(), low.as_str());
    let r = "ab".repeat(3);
    println!("{}", r.as_str());
    let o = "owned".to_owned();
    let o2 = "str".to_string();
    println!("{} {} {}", o.as_str(), o.len(), o2.as_str());

    let mut a = [5, 1, 4, 2, 3];
    println!("{:?} {:?} {:?} {:?}", a.first(), a.last(), a.get(2), a.get(7));
    a.swap(0, 4);
    a.reverse();
    println!("{} {} {} {} {}", a[0], a[1], a[2], a[3], a[4]);
    let (l, rr) = a.split_at(2);
    println!("{} {}", l.len(), rr[0]);
    if let Some(x) = a.first_mut() {
        *x = 10;
    }
    if let Some(x) = a.last_mut() {
        *x = 20;
    }
    if let Some(x) = a.get_mut(1) {
        *x += 100;
    }
    println!("{} {} {}", a[0], a[1], a[4]);
    let v = a.to_vec();
    println!("{} {}", v.len(), v[1]);
    let mut b = [0u8; 4];
    b.fill(7);
    b.copy_from_slice(&[1, 2, 3, 4]);
    println!("{} {}", b[0], b[3]);
    let e: [i32; 0] = [];
    println!("{:?} {:?}", e.first(), e.last());
}
