//@ rank: 3
//@ item: let Some(x) = .. else { return }
//@ src: RBE 8.6
fn parse_pair(s: &str) -> Option<(i32, i32)> {
    let Some((a, b)) = s.split_once(',') else {
        return None;
    };
    let Ok(a) = a.trim().parse::<i32>() else { return None };
    let Ok(b) = b.trim().parse::<i32>() else { return None };
    Some((a, b))
}
fn main() {
    println!("{:?} {:?} {:?}", parse_pair("1, 2"), parse_pair("x"), parse_pair("1,b"));
}
