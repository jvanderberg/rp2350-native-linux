//@ milestone: M5
// `format!`: a String through the runtime's String sink (std's
// String::new, rs_string_sink_init, the pieces as println!'s): specs,
// Debug of a derived type and of a String, nested format!, an empty one,
// one per loop iteration, the String moved out and pushed to.
#[derive(Debug)]
struct P { x: i32, y: f64 }
fn label(i: u32) -> String { format!("item{}", i) }
fn main() {
    let n = 42;
    let s = format!("n={} hex={:#x} pad=[{:>6}] {:?}", n, 255, "ab", P { x: 1, y: 2.5 });
    println!("{} ({})", s, s.len());
    let mut t = format!("{}-{}", format!("{:03}", 7), 'z');
    t.push('!');
    println!("{} {:?}", t, t);
    let e = format!("plain");
    println!("{}|{}|{}", e, format!(""), format!("{:-^9}", e.len()));
    let mut all = String::new();
    let mut i = 0;
    while i < 3 {
        let l = label(i);
        all.push_str(&l);
        all.push(' ');
        i += 1;
    }
    println!("{}{}", all, format!("{:.2}", 1.0f64 / 3.0));
}
