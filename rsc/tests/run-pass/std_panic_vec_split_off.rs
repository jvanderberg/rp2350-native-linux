//@ milestone: M5

fn main() {
    let mut v: Vec<u8> = Vec::new();
    v.push(1);
    let _t = v.split_off(2);
}
