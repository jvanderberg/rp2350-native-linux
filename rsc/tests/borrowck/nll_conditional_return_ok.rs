//@ milestone: M3
//@ expect: accept
// Borrows that end on one path before a later borrow: NLL accepts.
fn get_or_insert(slot: &mut Option<i32>) -> &mut i32 {
    match slot {
        Some(v) => v,
        None => {
            *slot = Some(0);
            match slot {
                Some(v) => v,
                None => unreachable!(),
            }
        }
    }
}

fn main() {
    let mut s = None;
    *get_or_insert(&mut s) += 5;
    println!("{:?}", s);
}
