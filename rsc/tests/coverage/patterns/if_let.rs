//@ rank: 1
//@ item: if let, if let ... else
//@ src: Book 6.3
fn main() {
    let config_max = Some(3u8);
    if let Some(max) = config_max {
        println!("The maximum is configured to be {max}");
    }
    let r: Result<i32, String> = Err("bad".to_string());
    if let Ok(v) = r {
        println!("ok {v}");
    } else if let Err(e) = &r {
        println!("err {e}");
    } else {
        println!("unreachable");
    }
    let v = vec![1, 2];
    if let [a, b] = v[..] { println!("{a} {b}"); }
}
