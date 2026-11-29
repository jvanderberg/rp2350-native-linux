//@ rank: 2
//@ item: an error enum with impl Display
//@ src: RBE 18.5
use std::fmt;
#[derive(Debug)]
enum BankError {
    Insufficient { needed: u32, available: u32 },
    AccountLocked,
}
impl fmt::Display for BankError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            BankError::Insufficient { needed, available } => write!(f, "need {needed}, have {available}"),
            BankError::AccountLocked => write!(f, "locked"),
        }
    }
}
fn withdraw(bal: u32, amt: u32, locked: bool) -> Result<u32, BankError> {
    if locked { return Err(BankError::AccountLocked); }
    if amt > bal { return Err(BankError::Insufficient { needed: amt, available: bal }); }
    Ok(bal - amt)
}
fn main() {
    println!("{:?}", withdraw(10, 3, false));
    for e in [withdraw(1, 3, false), withdraw(10, 3, true)] {
        if let Err(err) = e { println!("{err} / {err:?}"); }
    }
}
