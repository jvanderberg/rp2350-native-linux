//@ rank: 3
//@ item: a missing file: ErrorKind::NotFound, the error's Display
//@ src: Book 9.2
use std::fs::File;
use std::io::ErrorKind;
fn main() {
    match File::open("missing.txt") {
        Ok(_) => println!("opened?"),
        Err(e) => {
            println!("{:?}", e.kind());
            println!("{e}");
            match e.kind() {
                ErrorKind::NotFound => println!("not found"),
                other => println!("other: {other:?}"),
            }
        }
    }
    let r = std::fs::read_to_string("nope");
    if let Err(e) = r { println!("{}", e.kind() == ErrorKind::NotFound); }
}
