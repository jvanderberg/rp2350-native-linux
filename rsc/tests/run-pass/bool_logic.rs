//@ milestone: M1
fn yes(tag: i32) -> bool {
    println!("yes({})", tag);
    true
}

fn no(tag: i32) -> bool {
    println!("no({})", tag);
    false
}

fn main() {
    println!("-> {}", no(1) && yes(2));
    println!("-> {}", yes(3) || no(4));
    println!("-> {}", yes(5) && no(6));
    println!("-> {}", no(7) || yes(8));
    println!("-> {}", !no(9) && (no(10) || yes(11)));
    let x = true ^ false;
    let y = true & true | false;
    println!("{} {}", x, y);
}
