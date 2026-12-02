//@ milestone: M2
fn main() {
    let s = "abc";
    println!("[{:6}] [{:<6}] [{:>6}] [{:^6}] [{:^7}]", s, s, s, s, s);
    println!("[{:.2}] [{:6.2}] [{:>6.1}]", s, s, s);
    println!("[{:_^9}] [{:=>5}]", s, "toolong");
    println!("[{:?}] [{:8?}]", s, s);
    println!("[{:5}] [{:<3}] [{:>3}]", true, 'x', 'y');
    println!("[{:?}] [{:?}] [{:?}]", 'a', '\'', '\n');
    println!("[{:4}]", "é");
    let w = 7;
    let p = 2;
    println!("[{:w$}] [{:>1$}] [{:.*}] [{:.p$}]", s, 5, 3, 1.23456, 9.87654);
    println!("[{:>width$}]", s, width = w);
}
