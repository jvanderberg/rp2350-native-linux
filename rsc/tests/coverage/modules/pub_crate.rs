//@ rank: 3
//@ item: nested modules, pub(crate), pub use re-export
//@ src: Book 7.4
mod net {
    pub(crate) fn connect() -> String { format!("{}:{}", config::host(), config::PORT) }
    pub mod config {
        pub const PORT: u16 = 8080;
        pub(super) fn host() -> &'static str { "localhost" }
    }
    pub use self::config::PORT as DEFAULT_PORT;
}
pub(crate) use net::connect;
fn main() {
    println!("{} {}", connect(), net::DEFAULT_PORT);
}
