//! How statements and terminators touch IR locals (reads, writes,
//! address-taking), and the successors of a block: what the v0 lowering
//! uses to count uses, fuse checked arithmetic and elide dead
//! temporaries. Owner: workstream F.
//!
//! (The linear-scan allocator of IR locals that lived here is gone: the
//! LIR, [`crate::codegen::lower`]'s default, allocates its own virtual
//! registers.)

use alloc::vec;
use alloc::vec::Vec;

use crate::ir::*;

/// How a statement or terminator touches a local.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ev {
    /// reads its value
    Use,
    /// overwrites all of it
    Def,
    /// takes its address or accesses part of its memory
    Addr,
}

fn place(p: &Place, write: bool, addr: bool, f: &mut dyn FnMut(Local, Ev)) {
    for pr in &p.proj {
        if let Proj::Index(i) = pr {
            f(*i, Ev::Use);
        }
    }
    if p.proj.is_empty() {
        f(p.local, if addr { Ev::Addr } else if write { Ev::Def } else { Ev::Use });
    } else if p.proj[0] == Proj::Deref {
        f(p.local, Ev::Use);
    } else {
        f(p.local, Ev::Addr);
    }
}

fn operand(o: &Operand, f: &mut dyn FnMut(Local, Ev)) {
    if let Operand::Copy(p) | Operand::Move(p) = o {
        place(p, false, false, f);
    }
}

/// The events of one statement, reads before the write.
pub fn stmt_events(s: &Stmt, f: &mut dyn FnMut(Local, Ev)) {
    match &s.kind {
        StmtKind::Assign(p, rv) => {
            match rv {
                Rvalue::Use(o) | Rvalue::Repeat(o, _) | Rvalue::UnOp(_, o) | Rvalue::Cast(_, o, _) => operand(o, f),
                Rvalue::BinOp(_, a, b) | Rvalue::CheckedBinOp(_, a, b) => {
                    operand(a, f);
                    operand(b, f);
                }
                // a fake borrow touches nothing (no code reads or takes q)
                Rvalue::Ref(BorrowKind::Fake, _) => {}
                Rvalue::Ref(_, q) => place(q, false, true, f),
                Rvalue::Subslice(_, q, a, b) => {
                    place(q, false, true, f);
                    operand(a, f);
                    operand(b, f);
                }
                Rvalue::Aggregate(_, os) => {
                    for o in os {
                        operand(o, f);
                    }
                }
                Rvalue::Discriminant(q) | Rvalue::Len(q) => place(q, false, false, f),
                Rvalue::NullaryOp(..) => {}
            }
            place(p, true, false, f);
        }
        StmtKind::SetDiscriminant(p, _) => place(p, true, true, f),
        StmtKind::StorageLive(_) | StmtKind::StorageDead(_) | StmtKind::FakeRead(_) | StmtKind::Ascribe(..) | StmtKind::AscribeCall { .. } | StmtKind::AscribePlace(..) | StmtKind::Nop => {}
    }
}

pub fn term_events(t: &Terminator, f: &mut dyn FnMut(Local, Ev)) {
    match &t.kind {
        TermKind::Goto(_) | TermKind::FalseEdge { .. } | TermKind::Unreachable => {}
        TermKind::Return => f(RETURN_PLACE, Ev::Use),
        TermKind::SwitchInt { discr, .. } => operand(discr, f),
        TermKind::Call { func, args, dest, .. } => {
            if let Callee::Ptr(o) = func {
                operand(o, f);
            }
            for a in args {
                operand(a, f);
            }
            place(dest, true, false, f);
        }
        TermKind::Assert { cond, msg, .. } => {
            operand(cond, f);
            if let AssertKind::Bounds { len, index } = msg {
                operand(len, f);
                operand(index, f);
            }
        }
        // drop glue takes the place's address
        TermKind::Drop { place: p, .. } => place(p, false, true, f),
    }
}

pub fn successors(t: &Terminator) -> Vec<Bb> {
    match &t.kind {
        TermKind::Goto(b) | TermKind::Drop { target: b, .. } | TermKind::Assert { target: b, .. } => vec![*b],
        TermKind::FalseEdge { real, .. } => vec![*real],
        TermKind::SwitchInt { targets, otherwise, .. } => {
            let mut v: Vec<Bb> = targets.iter().map(|&(_, b)| b).collect();
            v.push(*otherwise);
            v
        }
        TermKind::Call { target, .. } => target.iter().copied().collect(),
        TermKind::Return | TermKind::Unreachable => Vec::new(),
    }
}
