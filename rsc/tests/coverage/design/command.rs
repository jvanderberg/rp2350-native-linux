//@ rank: 4
//@ item: std::process::Command
//@ src: RBE 20.5
//@ by-design: processes (std::process::Command)
use std::process::Command;
fn main() {
    let out = Command::new("echo").arg("hi").output();
    println!("{}", out.is_ok() || out.is_err());
}
