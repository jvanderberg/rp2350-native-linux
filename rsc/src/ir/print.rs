//! `--emit=ir`: the IR as MIR-like text. Stable for snapshot tests: bodies
//! in function order, floats as their bits, no addresses or hashes.

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::syntax::intern::Interner;
use crate::ty::{DataDef, FloatTy, IntTy, Mutbl, Tcx, TyKind};

pub struct Printer<'a> {
    pub tcx: &'a Tcx,
    pub sy: &'a Interner,
    pub out: String,
}

fn num(v: u64) -> String {
    crate::sema::num(v)
}

fn int_name(i: IntTy) -> &'static str {
    crate::sema::int_name(i)
}

/// Every body, in `FnId` order.
pub fn print_crate(tcx: &Tcx, sy: &Interner, bodies: &[Body]) -> String {
    let mut order: Vec<usize> = (0..bodies.len()).collect();
    // insertion sort by FnId (no driftsort, see syntax::sort_diags)
    for i in 1..order.len() {
        let mut j = i;
        while j > 0 && bodies[order[j - 1]].func > bodies[order[j]].func {
            order.swap(j - 1, j);
            j -= 1;
        }
    }
    let mut p = Printer { tcx, sy, out: String::new() };
    for (k, &i) in order.iter().enumerate() {
        if k > 0 {
            p.out.push('\n');
        }
        p.body(&bodies[i]);
    }
    p.out
}

pub fn print_body(tcx: &Tcx, sy: &Interner, b: &Body) -> String {
    let mut p = Printer { tcx, sy, out: String::new() };
    p.body(b);
    p.out
}

impl<'a> Printer<'a> {
    fn s(&mut self, s: &str) {
        self.out.push_str(s);
    }

    pub fn ty(&mut self, t: TyId) {
        if t.0 & (1 << 31) != 0 {
            self.s("?");
            self.s(&num((t.0 & !(1 << 31)) as u64));
            return;
        }
        match self.tcx.kind(t).clone() {
            TyKind::Dyn(tr, args) => {
                self.s("dyn #");
                self.s(&num(tr as u64));
                self.targs(&args);
            }
            TyKind::Bool => self.s("bool"),
            TyKind::Char => self.s("char"),
            TyKind::Int(i) => self.s(int_name(i)),
            TyKind::Float(FloatTy::F32) => self.s("f32"),
            TyKind::Float(FloatTy::F64) => self.s("f64"),
            TyKind::Str => self.s("str"),
            TyKind::Never => self.s("!"),
            TyKind::Tuple(ts) => {
                self.s("(");
                for (i, &x) in ts.iter().enumerate() {
                    if i > 0 {
                        self.s(", ");
                    }
                    self.ty(x);
                }
                if ts.len() == 1 {
                    self.s(",");
                }
                self.s(")");
            }
            TyKind::Ref(m, x) => {
                self.s(if m == Mutbl::Mut { "&mut " } else { "&" });
                self.ty(x);
            }
            TyKind::RawPtr(m, x) => {
                self.s(if m == Mutbl::Mut { "*mut " } else { "*const " });
                self.ty(x);
            }
            TyKind::Array(x, n) => {
                self.s("[");
                self.ty(x);
                self.s("; ");
                self.s(&num(n as u64));
                self.s("]");
            }
            TyKind::Slice(x) => {
                self.s("[");
                self.ty(x);
                self.s("]");
            }
            TyKind::Closure(c, _) => {
                self.s("{closure#");
                self.s(&num(c.0 as u64));
                self.s("}");
            }
            TyKind::Adt(a, args) => {
                self.s(self.sy.str(self.tcx.adt(a).name));
                if !args.is_empty() {
                    self.s("<");
                    for (i, &x) in args.iter().enumerate() {
                        if i > 0 {
                            self.s(", ");
                        }
                        self.ty(x);
                    }
                    self.s(">");
                }
            }
            TyKind::FnDef(f, _) => {
                self.s("fn {");
                let sym = self.tcx.func(f).symbol.clone();
                self.s(&sym);
                self.s("}");
            }
            TyKind::FnPtr(ps, r) => {
                self.s("fn(");
                for (i, &x) in ps.iter().enumerate() {
                    if i > 0 {
                        self.s(", ");
                    }
                    self.ty(x);
                }
                self.s(") -> ");
                self.ty(r);
            }
            TyKind::Param(n) => {
                self.s("T");
                self.s(&num(n as u64));
            }
        }
    }

    fn local(&mut self, l: Local) {
        self.s("_");
        self.s(&num(l.0 as u64));
    }

    fn body(&mut self, b: &Body) {
        let f = self.tcx.func(b.func);
        let sym = f.symbol.clone();
        self.s("fn ");
        self.s(&sym);
        self.s("(");
        for i in 1..=b.arg_count {
            if i > 1 {
                self.s(", ");
            }
            self.local(Local(i));
            self.s(": ");
            self.ty(b.locals[i as usize].ty);
        }
        self.s(") -> ");
        self.ty(b.locals[0].ty);
        self.s(" {\n");
        for (i, d) in b.locals.iter().enumerate() {
            if (i as u32) >= 1 && (i as u32) <= b.arg_count {
                continue;
            }
            self.s("    let ");
            if d.mutable && d.kind == LocalKind::User {
                self.s("mut ");
            }
            self.local(Local(i as u32));
            self.s(": ");
            self.ty(d.ty);
            self.s(";");
            if let Some(n) = d.name {
                self.s(" // ");
                self.s(self.sy.str(n));
            }
            self.s("\n");
        }
        for (t, c) in &b.box_frees {
            self.s("    box_free ");
            self.ty(*t);
            self.s(" = ");
            self.callee(b, c);
            self.s(";\n");
        }
        for (i, blk) in b.blocks.iter().enumerate() {
            self.s("\n    bb");
            self.s(&num(i as u64));
            self.s(": {\n");
            for st in blk.stmts.iter() {
                self.s("        ");
                self.stmt(b, &st.kind);
                self.s(";\n");
            }
            self.s("        ");
            self.term(b, &blk.term.kind);
            self.s(";\n    }\n");
        }
        self.s("}\n");
    }

    fn place_ty(&self, b: &Body, p: &Place, upto: usize) -> (TyId, Option<u32>) {
        let mut t = b.locals[p.local.0 as usize].ty;
        let mut var = None;
        for x in p.proj[..upto].iter() {
            let k = self.tcx.kind(t);
            match (*x, k) {
                (Proj::Deref, TyKind::Ref(_, i)) | (Proj::Deref, TyKind::RawPtr(_, i)) => {
                    t = *i;
                    var = None;
                }
                (Proj::Deref, TyKind::Adt(a, args)) if Some(*a) == self.tcx.lang.boxed => {
                    t = args[0];
                    var = None;
                }
                (Proj::Field(n), TyKind::Tuple(ts)) => {
                    t = ts[n as usize];
                    var = None;
                }
                (Proj::Field(n), TyKind::Adt(a, args)) => {
                    let fd = &self.tcx.adt(*a).variants[var.unwrap_or(0) as usize].fields[n as usize];
                    t = match self.tcx.kind(fd.ty) {
                        TyKind::Param(k) => args[*k as usize],
                        _ => fd.ty,
                    };
                    var = None;
                }
                (Proj::Index(_) | Proj::ConstIndex { .. }, TyKind::Array(e, _)) | (Proj::Index(_) | Proj::ConstIndex { .. }, TyKind::Slice(e)) => {
                    t = *e;
                    var = None;
                }
                // a closure's environment field (an upvar), as declared
                (Proj::Field(n), TyKind::Closure(c, _)) => {
                    t = self.tcx.closures[c.0 as usize].upvars[n as usize].ty;
                    var = None;
                }
                (Proj::Downcast(v), _) => var = Some(v),
                _ => {}
            }
        }
        (t, var)
    }

    fn place(&mut self, b: &Body, p: &Place) {
        let mut s = String::from("_");
        s.push_str(&num(p.local.0 as u64));
        for (i, x) in p.proj.iter().enumerate() {
            match *x {
                Proj::Deref => s = crate::sema::cat(&["(*", &s, ")"]),
                Proj::Field(n) => {
                    s.push('.');
                    s.push_str(&num(n as u64));
                }
                Proj::ConstIndex { offset, min_length, from_end } => {
                    s.push('[');
                    if from_end {
                        s.push('-');
                    }
                    s.push_str(&num(offset as u64));
                    s.push_str(" of ");
                    s.push_str(&num(min_length as u64));
                    s.push(']');
                }
                Proj::Subslice { from, to, from_end } => {
                    s.push('[');
                    s.push_str(&num(from as u64));
                    s.push_str(if from_end { "..-" } else { ".." });
                    s.push_str(&num(to as u64));
                    s.push(']');
                }
                Proj::Index(l) => {
                    s.push_str("[_");
                    s.push_str(&num(l.0 as u64));
                    s.push(']');
                }
                Proj::Downcast(v) => {
                    let (t, _) = self.place_ty(b, p, i);
                    let name = match self.tcx.kind(t) {
                        TyKind::Adt(a, _) => String::from(self.sy.str(self.tcx.adt(*a).variants[v as usize].name)),
                        _ => num(v as u64),
                    };
                    s = crate::sema::cat(&["(", &s, " as ", &name, ")"]);
                }
            }
        }
        self.s(&s);
    }

    fn operand(&mut self, b: &Body, o: &Operand) {
        match o {
            Operand::Copy(p) => {
                self.s("copy ");
                self.place(b, p);
            }
            Operand::Move(p) => {
                self.s("move ");
                self.place(b, p);
            }
            Operand::Const(c) => self.konst(c),
        }
    }

    fn konst(&mut self, c: &Const) {
        self.s("const ");
        let k = self.tcx.kind(c.ty).clone();
        match &c.kind {
            ConstKind::Vtable(t, d) => {
                self.s("vtable(");
                self.ty(*t);
                self.s(" as ");
                self.ty(*d);
                self.s(")");
            }
            ConstKind::Int(v) => match k {
                TyKind::Bool => self.s(if *v != 0 { "true" } else { "false" }),
                TyKind::Char => {
                    self.s("'");
                    match char::from_u32(*v as u32) {
                        Some(ch) if (' '..='~').contains(&ch) && ch != '\'' && ch != '\\' => self.out.push(ch),
                        _ => {
                            self.s("\\u{");
                            self.hex(*v);
                            self.s("}");
                        }
                    }
                    self.s("'");
                }
                TyKind::Int(it) => {
                    let bits = it.size() * 8;
                    if it.signed() && bits < 64 && (*v >> (bits - 1)) & 1 == 1 {
                        self.s("-");
                        self.s(&num((1u64 << bits) - *v));
                    } else if it.signed() && bits == 64 && (*v as i64) < 0 {
                        self.s("-");
                        self.s(&num((*v as i64).unsigned_abs()));
                    } else {
                        self.s(&num(*v));
                    }
                    self.s("_");
                    self.s(int_name(it));
                }
                _ => self.s(&num(*v)),
            },
            ConstKind::Float(bits) => {
                self.ty(c.ty);
                self.s(" 0x");
                self.hex(*bits);
            }
            ConstKind::Zst => {
                if k == TyKind::Tuple(Vec::new()) {
                    self.s("()");
                } else {
                    self.s("ZST: ");
                    self.ty(c.ty);
                }
            }
            ConstKind::Str(d) => self.data(*d),
            ConstKind::DataAddr(d) => {
                self.s("&");
                self.data(*d);
            }
            ConstKind::FnAddr(f) => {
                self.s("fn ");
                let sym = self.tcx.func(*f).symbol.clone();
                self.s(&sym);
            }
            ConstKind::GenericFnAddr(f, targs) => {
                self.s("fn ");
                let sym = self.tcx.func(*f).symbol.clone();
                self.s(&sym);
                self.targs(targs);
            }
        }
    }

    /// `::<T, U>`
    fn targs(&mut self, targs: &[TyId]) {
        self.s("::<");
        for (i, &t) in targs.iter().enumerate() {
            if i > 0 {
                self.s(", ");
            }
            self.ty(t);
        }
        self.s(">");
    }

    fn hex(&mut self, v: u64) {
        let digits = b"0123456789abcdef";
        let mut buf = [0u8; 16];
        let mut i = 16;
        let mut v = v;
        loop {
            i -= 1;
            buf[i] = digits[(v & 15) as usize];
            v >>= 4;
            if v == 0 {
                break;
            }
        }
        self.s(core::str::from_utf8(&buf[i..]).unwrap_or("?"));
    }

    fn data(&mut self, d: DataId) {
        match self.tcx.data[d.0 as usize].clone() {
            DataDef::Vtable { ty, .. } => {
                self.s("vtable of ");
                self.ty(ty);
            }
            DataDef::Bytes(bs) => {
                self.s("\"");
                for &c in bs.iter() {
                    match c {
                        b'"' => self.s("\\\""),
                        b'\\' => self.s("\\\\"),
                        b'\n' => self.s("\\n"),
                        b'\t' => self.s("\\t"),
                        b'\r' => self.s("\\r"),
                        0x20..=0x7e => self.out.push(c as char),
                        _ => {
                            self.s("\\x");
                            if c < 16 {
                                self.s("0");
                            }
                            self.hex(c as u64);
                        }
                    }
                }
                self.s("\"");
            }
            DataDef::Loc { file, line, col } => {
                self.s("loc(");
                let name = self.tcx.files.get(file.0 as usize).map(|f| f.name.clone()).unwrap_or_default();
                self.s(&name);
                self.s(":");
                self.s(&num(line as u64));
                self.s(":");
                self.s(&num(col as u64));
                self.s(")");
            }
            DataDef::Spec { fill, width, precision, flags, align, ty } => {
                self.s("spec(fill ");
                self.s(&num(fill as u64));
                self.s(", width ");
                self.s(&num(width as u64));
                self.s(", prec ");
                self.s(&num(precision as u64));
                self.s(", flags 0x");
                self.hex(flags as u64);
                self.s(", align ");
                self.s(&num(align as u64));
                self.s(", ty ");
                if ty == 0 {
                    self.s("0");
                } else {
                    self.out.push(ty as char);
                }
                self.s(")");
            }
            DataDef::Extern(name) => self.s(&name),
            DataDef::Static { ty, val } => {
                self.s("static ");
                self.ty(ty);
                self.s(" = ");
                self.data_val(&val);
            }
        }
    }

    fn data_val(&mut self, v: &crate::ty::DataVal) {
        use crate::ty::DataVal;
        match v {
            DataVal::Int(x) | DataVal::Float(x) => {
                self.s("0x");
                self.hex(*x);
            }
            DataVal::Zst => self.s("zst"),
            DataVal::Str(d) => self.data(*d),
            // (the target's contents, not its id: an imported crate's ids
            // are offset, G58)
            DataVal::Ref(d) => {
                self.s("&");
                self.data(*d);
            }
            DataVal::Agg(xs) | DataVal::Variant(_, xs) => {
                if let DataVal::Variant(n, _) = v {
                    self.s("variant ");
                    self.s(&num(*n as u64));
                }
                self.s("(");
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        self.s(", ");
                    }
                    self.data_val(x);
                }
                self.s(")");
            }
        }
    }

    fn binop(op: BinOp) -> &'static str {
        match op {
            BinOp::Add => "Add",
            BinOp::Sub => "Sub",
            BinOp::Mul => "Mul",
            BinOp::Div => "Div",
            BinOp::Rem => "Rem",
            BinOp::BitXor => "BitXor",
            BinOp::BitAnd => "BitAnd",
            BinOp::BitOr => "BitOr",
            BinOp::Shl => "Shl",
            BinOp::Shr => "Shr",
            BinOp::Eq => "Eq",
            BinOp::Ne => "Ne",
            BinOp::Lt => "Lt",
            BinOp::Le => "Le",
            BinOp::Gt => "Gt",
            BinOp::Ge => "Ge",
            BinOp::Offset => "Offset",
        }
    }

    fn borrow(&mut self, k: BorrowKind) {
        self.s(match k {
            BorrowKind::Shared => "&",
            BorrowKind::Mut => "&mut ",
            BorrowKind::TwoPhaseMut => "&two-phase mut ",
            BorrowKind::Fake => "&fake ",
            BorrowKind::Unique => "&uniq ",
        });
    }

    fn rvalue(&mut self, b: &Body, rv: &Rvalue) {
        match rv {
            Rvalue::Use(o) => self.operand(b, o),
            Rvalue::Ref(k, p) => {
                self.borrow(*k);
                self.place(b, p);
            }
            Rvalue::Repeat(o, n) => {
                self.s("[");
                self.operand(b, o);
                self.s("; ");
                self.s(&num(*n as u64));
                self.s("]");
            }
            Rvalue::BinOp(op, x, y) | Rvalue::CheckedBinOp(op, x, y) => {
                if matches!(rv, Rvalue::CheckedBinOp(..)) {
                    self.s("Checked");
                }
                self.s(Self::binop(*op));
                self.s("(");
                self.operand(b, x);
                self.s(", ");
                self.operand(b, y);
                self.s(")");
            }
            Rvalue::UnOp(op, x) => {
                self.s(if *op == UnOp::Not { "Not(" } else { "Neg(" });
                self.operand(b, x);
                self.s(")");
            }
            Rvalue::Cast(k, x, t) => {
                self.operand(b, x);
                self.s(" as ");
                self.ty(*t);
                self.s(match k {
                    CastKind::IntToInt => " (IntToInt)",
                    CastKind::IntToFloat => " (IntToFloat)",
                    CastKind::FloatToInt => " (FloatToInt)",
                    CastKind::FloatToFloat => " (FloatToFloat)",
                    CastKind::Unsize => " (Unsize)",
                    CastKind::FnToPtr => " (FnToPtr)",
                    CastKind::PtrToPtr => " (PtrToPtr)",
                });
            }
            Rvalue::Aggregate(AggKind::FatPtr(t), ops) => {
                // as rustc's MIR: `*const [T] from (data, len)`
                self.ty(*t);
                self.s(" from (");
                for (i, o) in ops.iter().enumerate() {
                    if i > 0 {
                        self.s(", ");
                    }
                    self.operand(b, o);
                }
                self.s(")");
            }
            Rvalue::Aggregate(k, ops) => {
                let (open, close) = match k {
                    AggKind::Tuple => {
                        self.s("(");
                        ("", ")")
                    }
                    AggKind::Array(_) | AggKind::FatPtr(_) => {
                        self.s("[");
                        ("", "]")
                    }
                    AggKind::Closure(c, _) => {
                        self.s("{closure#");
                        self.s(&num(c.0 as u64));
                        self.s("} {");
                        (" ", " }")
                    }
                    AggKind::Adt(a, v, args) => {
                        let ad = self.tcx.adt(*a);
                        let name = String::from(self.sy.str(ad.name));
                        let vname = String::from(self.sy.str(ad.variants[*v as usize].name));
                        self.s(&name);
                        if !args.is_empty() {
                            self.s("::<");
                            for (i, &x) in args.iter().enumerate() {
                                if i > 0 {
                                    self.s(", ");
                                }
                                self.ty(x);
                            }
                            self.s(">");
                        }
                        if ad.kind == crate::ty::AdtKind::Enum {
                            self.s("::");
                            self.s(&vname);
                        }
                        self.s(" {");
                        ("", " }")
                    }
                };
                self.s(open);
                for (i, o) in ops.iter().enumerate() {
                    if i > 0 {
                        self.s(", ");
                    } else if matches!(k, AggKind::Adt(..)) {
                        self.s(" ");
                    }
                    self.operand(b, o);
                }
                if matches!(k, AggKind::Tuple) && ops.len() == 1 {
                    self.s(",");
                }
                if matches!(k, AggKind::Adt(..)) && ops.is_empty() {
                    self.s("}");
                } else {
                    self.s(close);
                }
            }
            Rvalue::Discriminant(p) => {
                self.s("discriminant(");
                self.place(b, p);
                self.s(")");
            }
            Rvalue::Len(p) => {
                self.s("Len(");
                self.place(b, p);
                self.s(")");
            }
            Rvalue::Subslice(k, p, x, y) => {
                self.borrow(*k);
                self.place(b, p);
                self.s("[");
                self.operand(b, x);
                self.s("..");
                self.operand(b, y);
                self.s("]");
            }
            // as rustc's MIR
            Rvalue::NullaryOp(k, t) => {
                self.s(match k {
                    NullOp::SizeOf => "SizeOf(",
                    NullOp::AlignOf => "AlignOf(",
                    NullOp::IsCopy => "IsCopy(",
                    NullOp::NeedsDrop => "NeedsDrop(",
                    NullOp::IsSized => "IsSized(",
                    NullOp::ElemSize => "ElemSize(",
                });
                self.ty(*t);
                self.s(")");
            }
        }
    }

    fn stmt(&mut self, b: &Body, k: &StmtKind) {
        match k {
            StmtKind::Assign(p, rv) => {
                self.place(b, p);
                self.s(" = ");
                self.rvalue(b, rv);
            }
            StmtKind::StorageLive(l) => {
                self.s("StorageLive(");
                self.local(*l);
                self.s(")");
            }
            StmtKind::StorageDead(l) => {
                self.s("StorageDead(");
                self.local(*l);
                self.s(")");
            }
            StmtKind::SetDiscriminant(p, v) => {
                self.s("discriminant(");
                self.place(b, p);
                self.s(") = ");
                self.s(&num(*v as u64));
            }
            StmtKind::FakeRead(p) => {
                self.s("FakeRead(");
                self.place(b, p);
                self.s(")");
            }
            StmtKind::Ascribe(l, rs) => {
                self.s("Ascribe(_");
                self.s(&num(l.0 as u64));
                for r in rs {
                    self.s(", ");
                    if *r == u32::MAX {
                        self.s("_");
                    } else {
                        self.s("'");
                        self.s(&num(*r as u64));
                    }
                }
                self.s(")");
            }
            StmtKind::AscribePlace(p, rs) => {
                // `AscribePlace(_1.0, '1, _)`
                self.s("AscribePlace(");
                self.place(b, p);
                for r in rs {
                    self.s(", ");
                    if *r == u32::MAX {
                        self.s("_");
                    } else {
                        self.s("'");
                        self.s(&num(*r as u64));
                    }
                }
                self.s(")");
            }
            StmtKind::AscribeCall { lts, targs } => {
                // `AscribeCall(['1, _], [['0], []])`
                self.s("AscribeCall(");
                self.regions(lts);
                self.s(", [");
                for (i, t) in targs.iter().enumerate() {
                    if i > 0 {
                        self.s(", ");
                    }
                    self.regions(t);
                }
                self.s("])");
            }
            StmtKind::Nop => self.s("nop"),
        }
    }

    /// `['1, _]`: regions in Ascribe's encoding.
    fn regions(&mut self, rs: &[u32]) {
        self.s("[");
        for (i, r) in rs.iter().enumerate() {
            if i > 0 {
                self.s(", ");
            }
            if *r == u32::MAX {
                self.s("_");
            } else {
                self.s("'");
                self.s(&num(*r as u64));
            }
        }
        self.s("]");
    }

    fn bb(&mut self, x: Bb) {
        self.s("bb");
        self.s(&num(x.0 as u64));
    }

    fn callee(&mut self, b: &Body, func: &Callee) {
        match func {
            Callee::Fn(f) => {
                let sym = self.tcx.func(*f).symbol.clone();
                self.s(&sym);
            }
            Callee::Ptr(o) => {
                self.s("(");
                self.operand(b, o);
                self.s(")");
            }
            Callee::Generic(f, targs) => {
                let sym = self.tcx.func(*f).symbol.clone();
                self.s(&sym);
                self.targs(targs);
            }
            Callee::Trait(f, targs) => {
                self.s("trait ");
                let sym = self.tcx.func(*f).symbol.clone();
                self.s(&sym);
                self.targs(targs);
            }
            Callee::Virtual(k, f) => {
                self.s("virtual ");
                let sym = self.tcx.func(*f).symbol.clone();
                self.s(&sym);
                self.s("#");
                self.s(&num(*k as u64));
            }
        }
    }

    fn term(&mut self, b: &Body, k: &TermKind) {
        match k {
            TermKind::Goto(t) => {
                self.s("goto -> ");
                self.bb(*t);
            }
            TermKind::FalseEdge { real, imaginary } => {
                self.s("falseEdge -> [real: ");
                self.bb(*real);
                self.s(", imaginary: ");
                self.bb(*imaginary);
                self.s("]");
            }
            TermKind::SwitchInt { discr, targets, otherwise } => {
                self.s("switchInt(");
                self.operand(b, discr);
                self.s(") -> [");
                for (v, t) in targets.iter() {
                    self.s(&num(*v));
                    self.s(": ");
                    self.bb(*t);
                    self.s(", ");
                }
                self.s("otherwise: ");
                self.bb(*otherwise);
                self.s("]");
            }
            TermKind::Return => self.s("return"),
            TermKind::Unreachable => self.s("unreachable"),
            TermKind::Call { func, args, dest, target } => {
                self.place(b, dest);
                self.s(" = ");
                self.callee(b, func);
                self.s("(");
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        self.s(", ");
                    }
                    self.operand(b, a);
                }
                self.s(")");
                match target {
                    Some(t) => {
                        self.s(" -> ");
                        self.bb(*t);
                    }
                    None => self.s(" -> !"),
                }
            }
            TermKind::Assert { cond, expected, msg, target } => {
                self.s("assert(");
                if !*expected {
                    self.s("!");
                }
                self.operand(b, cond);
                self.s(", ");
                match msg {
                    AssertKind::Bounds { len, index } => {
                        self.s("Bounds(len ");
                        self.operand(b, len);
                        self.s(", index ");
                        self.operand(b, index);
                        self.s(")");
                    }
                    AssertKind::Overflow(op) => {
                        self.s("Overflow(");
                        self.s(Self::binop(*op));
                        self.s(")");
                    }
                    AssertKind::OverflowNeg => self.s("OverflowNeg"),
                    AssertKind::DivByZero => self.s("DivByZero"),
                    AssertKind::RemByZero => self.s("RemByZero"),
                }
                self.s(") -> ");
                self.bb(*target);
            }
            TermKind::Drop { place, target } => {
                self.s("drop(");
                self.place(b, place);
                self.s(") -> ");
                self.bb(*target);
            }
        }
    }
}
