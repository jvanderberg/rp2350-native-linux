// armrun test (G240): process::exit from a child thread ends the program
use std::thread;
use std::time::Duration;
fn main() {
    thread::spawn(|| { thread::sleep(Duration::from_millis(5)); println!("child exits the process"); std::process::exit(3); });
    loop { thread::sleep(Duration::from_millis(1)); }
}
