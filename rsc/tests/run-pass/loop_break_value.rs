//@ milestone: M1
fn first_square_over(limit: i32) -> i32 {
    let mut i = 0;
    loop {
        i += 1;
        if i * i > limit {
            break i * i;
        }
    }
}

fn main() {
    println!("{}", first_square_over(50));
    println!("{}", first_square_over(1000));
    let mut count = 0;
    let found = loop {
        count += 1;
        if count == 7 {
            break true;
        }
        if count > 100 {
            break false;
        }
    };
    println!("{} {}", found, count);
    let mut n = 0;
    loop {
        n += 1;
        if n == 3 {
            break;
        }
    }
    println!("n = {}", n);
}
