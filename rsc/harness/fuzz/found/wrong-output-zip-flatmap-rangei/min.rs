fn twice<A, F>(f: F, a: A) -> A
where
    F: Fn(A) -> A,
{
    f(f(a))
}
fn main_body() {
        {
            println!("main it {:?}", (-8i32..=-1i32).map(|x18| { println!("main fx {:?}", x18); x18 }).zip((13u8..20u8)).map(|(x19, x20)| 85i64).map(|x21: i64| { println!("main fx {:?}", x21); x21 }).flat_map(|x22: i64| 0u32..((83u32) & 3)).map(|x23| (x23 as i64) & 0xffff).sum::<i64>());
        }
}
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
fn main() -> io::Result<()> {
    main_body();
    Ok(())
}
