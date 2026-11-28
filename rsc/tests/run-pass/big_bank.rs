//@ milestone: M2
// Accounts and transactions, with errors.
struct Account {
    id: u32,
    owner: &'static str,
    balance: i64,
    frozen: bool,
}

enum Tx {
    Deposit { to: u32, amount: i64 },
    Withdraw { from: u32, amount: i64 },
    Transfer { from: u32, to: u32, amount: i64 },
    Freeze(u32),
}

enum TxError {
    NoAccount(u32),
    Insufficient { id: u32, needed: i64, have: i64 },
    Frozen(u32),
    BadAmount,
}

struct Bank {
    accounts: [Account; 4],
    log_count: u32,
}

impl Bank {
    fn find(&mut self, id: u32) -> Result<&mut Account, TxError> {
        for i in 0..self.accounts.len() {
            if self.accounts[i].id == id {
                return Ok(&mut self.accounts[i]);
            }
        }
        Err(TxError::NoAccount(id))
    }

    fn withdraw(&mut self, from: u32, amount: i64) -> Result<(), TxError> {
        if amount <= 0 {
            return Err(TxError::BadAmount);
        }
        let a = self.find(from)?;
        if a.frozen {
            return Err(TxError::Frozen(from));
        }
        if a.balance < amount {
            return Err(TxError::Insufficient { id: from, needed: amount, have: a.balance });
        }
        a.balance -= amount;
        Ok(())
    }

    fn deposit(&mut self, to: u32, amount: i64) -> Result<(), TxError> {
        if amount <= 0 {
            return Err(TxError::BadAmount);
        }
        let a = self.find(to)?;
        if a.frozen {
            return Err(TxError::Frozen(to));
        }
        a.balance += amount;
        Ok(())
    }

    fn apply(&mut self, tx: &Tx) -> Result<(), TxError> {
        self.log_count += 1;
        match *tx {
            Tx::Deposit { to, amount } => self.deposit(to, amount),
            Tx::Withdraw { from, amount } => self.withdraw(from, amount),
            Tx::Transfer { from, to, amount } => {
                self.find(to)?;
                self.withdraw(from, amount)?;
                self.deposit(to, amount)
            }
            Tx::Freeze(id) => {
                let a = self.find(id)?;
                a.frozen = true;
                Ok(())
            }
        }
    }

    fn total(&self) -> i64 {
        let mut t = 0;
        for i in 0..self.accounts.len() {
            t += self.accounts[i].balance;
        }
        t
    }
}

fn main() {
    let mut bank = Bank {
        accounts: [
            Account { id: 1, owner: "ada", balance: 100, frozen: false },
            Account { id: 2, owner: "bob", balance: 50, frozen: false },
            Account { id: 3, owner: "cy", balance: 0, frozen: false },
            Account { id: 7, owner: "dee", balance: 1000, frozen: false },
        ],
        log_count: 0,
    };
    let txs = [
        Tx::Deposit { to: 3, amount: 25 },
        Tx::Transfer { from: 1, to: 2, amount: 70 },
        Tx::Transfer { from: 1, to: 2, amount: 70 },
        Tx::Withdraw { from: 9, amount: 1 },
        Tx::Freeze(7),
        Tx::Withdraw { from: 7, amount: 10 },
        Tx::Deposit { to: 2, amount: -5 },
        Tx::Transfer { from: 2, to: 5, amount: 1 },
        Tx::Withdraw { from: 2, amount: 120 },
    ];
    for i in 0..txs.len() {
        match bank.apply(&txs[i]) {
            Ok(()) => println!("tx {}: ok", i),
            Err(TxError::NoAccount(id)) => println!("tx {}: no account {}", i, id),
            Err(TxError::Insufficient { id, needed, have }) => {
                println!("tx {}: account {} needs {} but has {}", i, id, needed, have)
            }
            Err(TxError::Frozen(id)) => println!("tx {}: account {} is frozen", i, id),
            Err(TxError::BadAmount) => println!("tx {}: bad amount", i),
        }
    }
    for i in 0..bank.accounts.len() {
        let a = &bank.accounts[i];
        println!("{:>2} {:<4} {:>6} {}", a.id, a.owner, a.balance, if a.frozen { "frozen" } else { "" });
    }
    println!("total {} after {} transactions", bank.total(), bank.log_count);
}
