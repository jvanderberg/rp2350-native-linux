//@ milestone: M6
// WORKAROUND COPY of tests/ports/stack_vm.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, P4 = G41.
// Remove it when tests/ports/stack_vm.rs passes as written.
// stack_vm: an assembler and interpreter for a tiny stack machine. The
// program text (on stdin) has labels, comments and a handful of ops; errors
// carry line numbers and are reported through Result and `?`.
use std::collections::HashMap;
use std::fmt;
use std::io::{self, Read};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Push(i64),
    Pop,
    Dup,
    Swap,
    Over,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Lt,
    Jmp(usize),
    Jz(usize),
    Call(usize),
    Ret,
    Load(u8),
    Store(u8),
    Print,
    Emit,
    Halt,
}

#[derive(Debug)]
enum AsmError {
    UnknownOp { line: usize, op: String },
    BadArg { line: usize, arg: String },
    MissingArg { line: usize },
    UndefinedLabel(String),
}

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            AsmError::UnknownOp { line, op } => write!(f, "line {}: unknown op `{}`", line, op),
            AsmError::BadArg { line, arg } => write!(f, "line {}: bad argument `{}`", line, arg),
            AsmError::MissingArg { line } => write!(f, "line {}: missing argument", line),
            AsmError::UndefinedLabel(l) => write!(f, "undefined label `{}`", l),
        }
    }
}

#[derive(Debug, PartialEq)]
enum VmError {
    StackUnderflow(usize),
    DivByZero(usize),
    BadJump(usize),
    StepLimit,
}

enum Arg<'a> {
    None,
    Num(i64),
    Label(&'a str),
}

fn parse_arg(line: usize, s: Option<&str>) -> Result<i64, AsmError> {
    let s = s.ok_or(AsmError::MissingArg { line })?;
    s.parse::<i64>().map_err(|_| AsmError::BadArg { line, arg: s.to_string() })
}

fn assemble(src: &str) -> Result<Vec<Op>, AsmError> {
    let mut labels: HashMap<&str, usize> = HashMap::new();
    let mut pending: Vec<(usize, &str, Arg)> = Vec::new();
    for (i, raw) in src.lines().enumerate() {
        let line = i + 1;
        let text = match raw.find(';') {
            Some(at) => &raw[..at],
            None => raw,
        }
        .trim();
        if text.is_empty() {
            continue;
        }
        if let Some(label) = text.strip_suffix(':') {
            labels.insert(label, pending.len());
            continue;
        }
        let mut parts = text.split_whitespace();
        let op = parts.next().unwrap();
        let arg = match op {
            "push" => Arg::Num(parse_arg(line, parts.next())?),
            "load" | "store" => {
                let n = parse_arg(line, parts.next())?;
                if !(0..16).contains(&n) {
                    return Err(AsmError::BadArg { line, arg: n.to_string() });
                }
                Arg::Num(n)
            }
            "jmp" | "jz" | "call" => Arg::Label(parts.next().ok_or(AsmError::MissingArg { line })?),
            _ => Arg::None,
        };
        pending.push((line, op, arg));
    }

    let mut code = Vec::with_capacity(pending.len());
    for (line, op, arg) in pending {
        let target = |name: &str| -> Result<usize, AsmError> {
            labels.get(name).copied().ok_or_else(|| AsmError::UndefinedLabel(name.to_string()))
        };
        let op = match (op, arg) {
            ("push", Arg::Num(n)) => Op::Push(n),
            ("load", Arg::Num(n)) => Op::Load(n as u8),
            ("store", Arg::Num(n)) => Op::Store(n as u8),
            ("jmp", Arg::Label(l)) => Op::Jmp(target(l)?),
            ("jz", Arg::Label(l)) => Op::Jz(target(l)?),
            ("call", Arg::Label(l)) => Op::Call(target(l)?),
            ("pop", _) => Op::Pop,
            ("dup", _) => Op::Dup,
            ("swap", _) => Op::Swap,
            ("over", _) => Op::Over,
            ("add", _) => Op::Add,
            ("sub", _) => Op::Sub,
            ("mul", _) => Op::Mul,
            ("div", _) => Op::Div,
            ("mod", _) => Op::Mod,
            ("eq", _) => Op::Eq,
            ("lt", _) => Op::Lt,
            ("ret", _) => Op::Ret,
            ("print", _) => Op::Print,
            ("emit", _) => Op::Emit,
            ("halt", _) => Op::Halt,
            (other, _) => return Err(AsmError::UnknownOp { line, op: other.to_string() }),
        };
        code.push(op);
    }
    Ok(code)
}

struct Vm<'a> {
    code: &'a [Op],
    stack: Vec<i64>,
    calls: Vec<usize>,
    regs: [i64; 16],
    out: String,
    steps: u64,
}

impl<'a> Vm<'a> {
    fn new(code: &'a [Op]) -> Self {
        Vm { code, stack: Vec::new(), calls: Vec::new(), regs: [0; 16], out: String::new(), steps: 0 }
    }

    fn pop(&mut self, pc: usize) -> Result<i64, VmError> {
        self.stack.pop().ok_or(VmError::StackUnderflow(pc))
    }

    fn binop(&mut self, pc: usize, f: impl Fn(i64, i64) -> Option<i64>) -> Result<(), VmError> {
        let b = self.pop(pc)?;
        let a = self.pop(pc)?;
        let r = f(a, b).ok_or(VmError::DivByZero(pc))?;
        self.stack.push(r);
        Ok(())
    }

    fn run(&mut self, limit: u64) -> Result<(), VmError> {
        let mut pc = 0;
        while pc < self.code.len() {
            self.steps += 1;
            if self.steps > limit {
                return Err(VmError::StepLimit);
            }
            let op = self.code[pc];
            pc += 1;
            match op {
                Op::Push(n) => self.stack.push(n),
                Op::Pop => {
                    self.pop(pc)?;
                }
                Op::Dup => {
                    let a = self.pop(pc)?;
                    self.stack.extend_from_slice(&[a, a]);
                }
                Op::Swap => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(b);
                    self.stack.push(a);
                }
                Op::Over => {
                    let n = self.stack.len();
                    if n < 2 {
                        return Err(VmError::StackUnderflow(pc));
                    }
                    self.stack.push(self.stack[n - 2]);
                }
                Op::Add => self.binop(pc, |a, b| Some(a.wrapping_add(b)))?,
                Op::Sub => self.binop(pc, |a, b| Some(a.wrapping_sub(b)))?,
                Op::Mul => self.binop(pc, |a, b| Some(a.wrapping_mul(b)))?,
                Op::Div => self.binop(pc, |a, b| a.checked_div(b))?,
                Op::Mod => self.binop(pc, |a, b| a.checked_rem(b))?,
                Op::Eq => self.binop(pc, |a, b| Some((a == b) as i64))?,
                Op::Lt => self.binop(pc, |a, b| Some(if a < b { 1 } else { 0 }))?,
                Op::Jmp(t) => pc = t,
                Op::Jz(t) => {
                    if self.pop(pc)? == 0 {
                        pc = t;
                    }
                }
                Op::Call(t) => {
                    self.calls.push(pc);
                    pc = t;
                }
                Op::Ret => pc = self.calls.pop().ok_or(VmError::BadJump(pc))?,
                Op::Load(r) => self.stack.push(self.regs[r as usize]),
                Op::Store(r) => self.regs[r as usize] = self.pop(pc)?,
                Op::Print => {
                    let v = self.pop(pc)?;
                    self.out += &v.to_string();
                    self.out.push('\n');
                }
                Op::Emit => {
                    let v = self.pop(pc)?;
                    self.out.push((v as u8) as char);
                }
                Op::Halt => break,
            }
        }
        Ok(())
    }
}

fn main() {
    let mut src = String::new();
    io::stdin().read_to_string(&mut src).unwrap();
    // The input holds several programs separated by "---" lines.
    for (n, prog) in src.split("---\n").enumerate() {
        print!("program {}: ", n);
        let code = match assemble(prog) {
            Ok(code) => code,
            Err(e) => {
                println!("assembly failed: {}", e);
                continue;
            }
        };
        println!("{} ops", code.len());
        let mut vm = Vm::new(&code);
        let result = vm.run(100_000);
        print!("{}", vm.out);
        match result {
            Ok(()) => println!("  ok after {} steps, stack {:?}", vm.steps, vm.stack),
            Err(e) => println!("  error {:?} after {} steps", e, vm.steps),
        }
    }
}
