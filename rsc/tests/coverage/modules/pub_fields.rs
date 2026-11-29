//@ rank: 2
//@ item: pub struct with private fields and a constructor
//@ src: Book 7.3
mod bank {
    pub struct Account {
        pub owner: String,
        balance: i64,
    }
    impl Account {
        pub fn new(owner: &str) -> Self { Account { owner: owner.to_string(), balance: 0 } }
        pub fn deposit(&mut self, n: i64) { self.balance += n; }
        pub fn balance(&self) -> i64 { self.balance }
    }
    pub enum Kind { Checking, Savings }
}
fn main() {
    let mut a = bank::Account::new("ann");
    a.deposit(50);
    a.owner.push('!');
    let k = bank::Kind::Savings;
    let n = match k { bank::Kind::Checking => 0, bank::Kind::Savings => 1 };
    println!("{} {} {n}", a.owner, a.balance());
}
