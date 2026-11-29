//@ milestone: M6
// WORKAROUND COPY of tests/ports/ledger.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P11 = G48, P41 = G92.
// Remove it when tests/ports/ledger.rs passes as written.
// ledger: a small bank ledger over files. It reads a journal (stdin, saved
// to journal.txt first), applies deposits, withdrawals and transfers with
// validation, writes a report and a CSV export through BufWriter, appends
// an audit log, reads them back, and handles io errors by kind. The exit
// status is the number of rejected entries.
//@ run-args: journal.txt report.txt
use std::collections::HashMap;
use std::env;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, ErrorKind, Read, Write};
use std::process;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct AccountId(u32);

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{:04}", self.0)
    }
}

/// Money in cents, printed as dollars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Cents(i64);

impl fmt::Display for Cents {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let s = format!("{}${}.{:02}", sign, self.0.abs() / 100, self.0.abs() % 100);
        f.pad(&s)
    }
}

impl std::str::FromStr for Cents {
    type Err = String;
    fn from_str(s: &str) -> Result<Cents, String> {
        let (whole, frac) = s.split_once('.').unwrap_or((s, "0"));
        if frac.len() > 2 {
            return Err(format!("too many decimals in {}", s));
        }
        let w: i64 = whole.parse().map_err(|_| format!("bad amount {:?}", s))?;
        let f: i64 = format!("{:0<2}", frac).parse().map_err(|_| format!("bad amount {:?}", s))?;
        Ok(Cents(w * 100 + if w < 0 { -f } else { f }))
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Open { id: AccountId, owner: String, limit: Cents },
    Deposit { id: AccountId, amount: Cents },
    Withdraw { id: AccountId, amount: Cents },
    Transfer { from: AccountId, to: AccountId, amount: Cents },
    Close { id: AccountId },
}

#[derive(Debug)]
enum LedgerError {
    Parse(usize, String),
    NoAccount(AccountId),
    Duplicate(AccountId),
    Insufficient { id: AccountId, balance: Cents, wanted: Cents },
    NotEmpty(AccountId, Cents),
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LedgerError::Parse(line, msg) => write!(f, "line {}: {}", line, msg),
            LedgerError::NoAccount(id) => write!(f, "no account {}", id),
            LedgerError::Duplicate(id) => write!(f, "account {} already exists", id),
            LedgerError::Insufficient { id, balance, wanted } => {
                write!(f, "{} has {} but needs {}", id, balance, wanted)
            }
            LedgerError::NotEmpty(id, b) => write!(f, "cannot close {} holding {}", id, b),
        }
    }
}

fn parse_entry(line_no: usize, line: &str) -> Result<Option<Entry>, LedgerError> {
    let line = line.split('#').next().unwrap().trim();
    if line.is_empty() {
        return Ok(None);
    }
    let perr = |m: String| LedgerError::Parse(line_no, m);
    let parts: Vec<&str> = line.split_whitespace().collect();
    let id = |s: &str| -> Result<AccountId, LedgerError> {
        s.parse::<u32>().map(|n| AccountId(n)).map_err(|_| LedgerError::Parse(line_no, format!("bad account {:?}", s)))
    };
    let amount = |s: &str| -> Result<Cents, LedgerError> { s.parse::<Cents>().map_err(|m| LedgerError::Parse(line_no, m)) };
    let e = match parts.as_slice() {
        ["open", a, owner, limit] => Entry::Open { id: id(a)?, owner: owner.to_string(), limit: amount(limit)? },
        ["open", a, owner] => Entry::Open { id: id(a)?, owner: owner.to_string(), limit: Cents(0) },
        ["deposit", a, amt] => Entry::Deposit { id: id(a)?, amount: amount(amt)? },
        ["withdraw", a, amt] => Entry::Withdraw { id: id(a)?, amount: amount(amt)? },
        ["transfer", a, b, amt] => Entry::Transfer { from: id(a)?, to: id(b)?, amount: amount(amt)? },
        ["close", a] => Entry::Close { id: id(a)? },
        [verb, ..] => return Err(perr(format!("unknown entry {:?}", verb))),
        [] => unreachable!(),
    };
    Ok(Some(e))
}

#[derive(Debug)]
struct Account {
    owner: String,
    balance: Cents,
    limit: Cents, // overdraft allowed
    history: Vec<i64>,
}

#[derive(Default)]
struct Bank {
    accounts: HashMap<AccountId, Account>,
    closed: Vec<(AccountId, String)>,
}

impl Bank {
    fn account(&mut self, id: AccountId) -> Result<&mut Account, LedgerError> {
        self.accounts.get_mut(&id).ok_or(LedgerError::NoAccount(id))
    }

    fn take(&mut self, id: AccountId, amount: Cents) -> Result<(), LedgerError> {
        let acct = self.account(id)?;
        if acct.balance.0 - amount.0 < -acct.limit.0 {
            return Err(LedgerError::Insufficient { id, balance: acct.balance, wanted: amount });
        }
        acct.balance.0 -= amount.0;
        acct.history.push(-amount.0);
        Ok(())
    }

    fn apply(&mut self, e: &Entry) -> Result<(), LedgerError> {
        match e {
            Entry::Open { id, owner, limit } => {
                if self.accounts.contains_key(id) {
                    return Err(LedgerError::Duplicate(*id));
                }
                let a = Account { owner: owner.clone(), balance: Cents(0), limit: *limit, history: vec![] };
                self.accounts.insert(*id, a);
            }
            Entry::Deposit { id, amount } => {
                let a = self.account(*id)?;
                a.balance.0 += amount.0;
                a.history.push(amount.0);
            }
            Entry::Withdraw { id, amount } => self.take(*id, *amount)?,
            Entry::Transfer { from, to, amount } => {
                self.account(*to)?; // check before taking
                self.take(*from, *amount)?;
                let a = self.account(*to)?;
                a.balance.0 += amount.0;
                a.history.push(amount.0);
            }
            Entry::Close { id } => {
                let bal = self.account(*id)?.balance;
                if bal != Cents(0) {
                    return Err(LedgerError::NotEmpty(*id, bal));
                }
                let a = self.accounts.remove(id).unwrap();
                self.closed.push((*id, a.owner));
            }
        }
        Ok(())
    }

    fn sorted_ids(&self) -> Vec<AccountId> {
        let mut ids: Vec<AccountId> = self.accounts.keys().copied().collect();
        ids.sort();
        ids
    }
}

fn write_report(path: &str, bank: &Bank, rejected: &[String]) -> io::Result<usize> {
    let mut w = BufWriter::new(File::create(path)?);
    writeln!(w, "{:<6} {:<8} {:>12} {:>6} {:>12}", "acct", "owner", "balance", "moves", "largest")?;
    let mut lines = 1;
    for id in bank.sorted_ids() {
        let a = &bank.accounts[&id];
        let largest = a.history.iter().map(|x| x.abs()).max().map(|c| Cents(c)).unwrap_or_default();
        writeln!(w, "{:<6} {:<8} {:>12} {:>6} {:>12}", id.to_string(), a.owner, a.balance, a.history.len(), largest)?;
        lines += 1;
    }
    let total: i64 = bank.accounts.values().map(|a| a.balance.0).sum();
    writeln!(w, "total {}", Cents(total))?;
    for (id, owner) in &bank.closed {
        writeln!(w, "closed {} ({})", id, owner)?;
    }
    for r in rejected {
        writeln!(w, "rejected: {}", r)?;
    }
    w.flush()?;
    Ok(lines + 1 + bank.closed.len() + rejected.len())
}

fn audit(msg: &str) -> io::Result<()> {
    let mut old = match fs::read_to_string("audit.log") {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    old.push_str(msg);
    old.push('\n');
    let mut f = File::create("audit.log")?;
    f.write_all(old.as_bytes())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: {} JOURNAL REPORT", args[0]);
        process::exit(64);
    }
    let (journal, report) = (&args[1], &args[2]);

    // Missing files, by kind, before anything exists.
    match File::open(journal) {
        Err(e) if e.kind() == ErrorKind::NotFound => println!("{} not there yet: {}", journal, e),
        Err(e) => println!("unexpected: {:?}", e),
        Ok(_) => println!("{} already exists?", journal),
    }
    let mut stdin_text = String::new();
    io::stdin().read_to_string(&mut stdin_text).expect("stdin");
    fs::write(journal, &stdin_text).expect("save journal");

    let mut bank = Bank::default();
    let mut rejected = Vec::new();
    let reader = BufReader::new(File::open(journal).expect("open journal"));
    for (i, line) in reader.lines().enumerate() {
        let line = line.expect("read");
        let result = parse_entry(i + 1, &line).and_then(|e| match e {
            Some(e) => bank.apply(&e).map(|()| Some(e)),
            None => Ok(None),
        });
        match result {
            Ok(Some(e)) => audit(&format!("ok {:?}", e)).unwrap(),
            Ok(None) => {}
            Err(err) => {
                audit(&format!("rejected line {}: {}", i + 1, err)).unwrap();
                rejected.push(err.to_string());
            }
        }
    }

    let n = write_report(report, &bank, &rejected).expect("write report");
    println!("wrote {} lines to {}", n, report);
    let text = fs::read_to_string(report).unwrap();
    print!("{}", text);
    assert_eq!(text.lines().count(), n);

    let log = fs::read_to_string("audit.log").unwrap();
    let oks = log.lines().filter(|l| l.starts_with("ok ")).count();
    println!("audit: {} lines, {} ok, last: {}", log.lines().count(), oks, log.lines().last().unwrap_or(""));
    let bytes = fs::read("audit.log").unwrap();
    println!("audit.log is {} bytes, {} newlines", bytes.len(), bytes.iter().filter(|&&b| b == b'\n').count());

    fs::remove_file("audit.log").unwrap();
    match fs::remove_file("audit.log") {
        Ok(()) => println!("removed twice?"),
        Err(e) => println!("second remove: {:?} ({})", e.kind(), e),
    }
    match fs::read_to_string("no/such/dir/file") {
        Ok(_) => println!("read a missing file?"),
        Err(e) => println!("missing dir: {}", e),
    }
    for amt in ["12.5", "0.07", "-3.10", "1.234", "x"] {
        println!("{:>6} -> {:?}", amt, amt.parse::<Cents>().map(|c| c.to_string()));
    }
    process::exit(rejected.len() as i32);
}
