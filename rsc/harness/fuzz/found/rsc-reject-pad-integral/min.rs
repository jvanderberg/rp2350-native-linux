use std::fmt;

struct Hx(u32);

impl fmt::Display for Hx {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad_integral(true, "0x", &format!("{:x}", self.0))
    }
}

fn main() {
    println!("[{}] [{:8}] [{:#}] [{:#010}] [{:+}]", Hx(255), Hx(255), Hx(255), Hx(255), Hx(3));
}
