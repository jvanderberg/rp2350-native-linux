// args, exit statuses, main's Err, SIGPIPE, and how stdout's line buffer
// interleaves with unbuffered stderr.
use std::io::Write;
#[derive(Debug)]
#[allow(dead_code)]
struct Bad { code: i32 }
fn main() -> Result<(), Bad> {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "args" => { for (i, a) in args.iter().enumerate().skip(1) { println!("{} [{}] {}", i, a, a.len()); } }
        "exit" => { println!("line"); print!("partial"); std::process::exit(3); }
        "exit0" => { print!("partial"); std::process::exit(0); }
        "err" => { println!("line"); print!("partial"); return Err(Bad { code: 7 }); }
        "ok" => { print!("no newline at exit"); }
        "pipe" => { loop { println!("yyyy"); } }
        "order" => {
            print!("a"); eprint!("E1 "); println!("b"); eprint!("E2 ");
            print!("c\nd"); eprint!("E3 ");
            let big = "x".repeat(1500); print!("{}", big); eprint!("E4 ");
            print!("tail"); eprint!("E5 ");
            let mid = "y".repeat(1022); print!("{}", mid); eprint!("E6 ");
            print!("zz"); eprint!("E7 ");
            std::io::stdout().flush().unwrap(); eprint!("E8 ");
            print!("one\ntwo\nthree"); eprint!("E9 ");
            print!("end"); eprintln!("E10");
        }
        _ => {}
    }
    Ok(())
}
