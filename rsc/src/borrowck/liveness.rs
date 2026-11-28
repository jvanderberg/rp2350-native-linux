//! Backward liveness of locals (plan 5.2 item 3), with rustc's def/use
//! rules: assigning a whole local defines it; assigning through a deref
//! uses the pointer; assigning a field neither defines nor uses.
//!
//! `Drop` is not a use here. A local that is live only for its drop keeps
//! its regions live only if a user `Drop` impl could see them, and before
//! M6 no type with a `Drop` impl has regions (no lifetime parameters on
//! structs), while the library containers are `#[may_dangle]`. M5/M6 add
//! drop-liveness for `Box<T>` and ADTs with lifetime parameters.

use super::dataflow::{Analysis, Sink};
use super::moves::rv_operands;
use crate::ir::{Body, Callee, Operand, Place, Proj, Rvalue, StmtKind, TermKind, RETURN_PLACE};

pub struct Liveness {
    pub n: usize,
}

fn use_place<S: Sink>(p: &Place, s: &mut S) {
    s.gen(p.local.0 as usize);
    for e in &p.proj {
        if let Proj::Index(i) = e {
            s.gen(i.0 as usize);
        }
    }
}

fn use_operand<S: Sink>(o: &Operand, s: &mut S) {
    if let Operand::Copy(p) | Operand::Move(p) = o {
        use_place(p, s);
    }
}

/// The destination of an assignment or call.
fn def_place<S: Sink>(p: &Place, s: &mut S) {
    if p.proj.is_empty() {
        s.kill(p.local.0 as usize);
    } else if p.proj.contains(&Proj::Deref) {
        use_place(p, s);
    } else {
        for e in &p.proj {
            if let Proj::Index(i) = e {
                s.gen(i.0 as usize);
            }
        }
    }
}

impl Analysis for Liveness {
    const BACKWARD: bool = true;
    fn domain(&self) -> usize {
        self.n
    }
    fn effect<S: Sink>(&self, body: &Body, bb: usize, idx: usize, s: &mut S) {
        let b = &body.blocks[bb];
        if idx < b.stmts.len() {
            match &b.stmts[idx].kind {
                StmtKind::Assign(p, rv) => {
                    def_place(p, s);
                    match rv {
                        Rvalue::Ref(_, q) | Rvalue::Subslice(_, q, _, _) | Rvalue::Len(q) | Rvalue::Discriminant(q) => {
                            use_place(q, s)
                        }
                        _ => {}
                    }
                    rv_operands(rv, |o| use_operand(o, s));
                }
                StmtKind::FakeRead(p) | StmtKind::SetDiscriminant(p, _) => use_place(p, s),
                _ => {}
            }
            return;
        }
        match &b.term.kind {
            TermKind::SwitchInt { discr, .. } => use_operand(discr, s),
            TermKind::Return => s.gen(RETURN_PLACE.0 as usize),
            TermKind::Call { func, args, dest, .. } => {
                def_place(dest, s);
                if let Callee::Ptr(o) = func {
                    use_operand(o, s);
                }
                for o in args {
                    use_operand(o, s);
                }
            }
            TermKind::Assert { cond, .. } => use_operand(cond, s),
            _ => {}
        }
    }
}
