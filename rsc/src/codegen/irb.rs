//! A small hand builder of IR for the lowering tests, until semantic
//! analysis builds it (workstream E). Test-only.

use alloc::string::String;
use alloc::vec::Vec;

use crate::diag::FileId;
use crate::ir::*;
use crate::syntax::ast::Sp;
use crate::syntax::intern::{Interner, Sym};
use crate::ty::*;

pub struct Crate {
    pub tcx: Tcx,
    pub bodies: Vec<Body>,
    pub src: Vec<u8>,
    sy: Interner,
    pub stdout: DataId,
    pub display: DataId,
    pub rs_write: FnId,
    pub fmt_i32: FnId,
    pub fmt_u32: FnId,
    pub fmt_i64: FnId,
    pub fmt_u64: FnId,
    pub fmt_bool: FnId,
    pub fmt_f64: FnId,
    pub fmt_str: FnId,
}

impl Crate {
    /// A crate whose one source file is `src`, named `t.rs`.
    pub fn new(src: &str) -> Crate {
        let mut tcx = Tcx::new();
        tcx.files.push(SourceFile::new(String::from("t.rs"), src.as_bytes()));
        let stdout = tcx.add_data(DataDef::Extern(String::from("rs_stdout")));
        let display = tcx.add_data(DataDef::Extern(String::from("rs_spec_display")));
        let mut c = Crate {
            tcx,
            bodies: Vec::new(),
            src: src.as_bytes().to_vec(),
            sy: Interner::new(),
            stdout,
            display,
            rs_write: FnId(0),
            fmt_i32: FnId(0),
            fmt_u32: FnId(0),
            fmt_i64: FnId(0),
            fmt_u64: FnId(0),
            fmt_bool: FnId(0),
            fmt_f64: FnId(0),
            fmt_str: FnId(0),
        };
        let (p, s, i32t) = (c.ptr_u8(), c.str_ref(), c.int(IntTy::I32));
        c.rs_write = c.ext_fn("rs_write", &[p, s], i32t, false);
        let (u32t, i64t, u64t, b, f64t) = (c.int(IntTy::U32), c.int(IntTy::I64), c.int(IntTy::U64), c.bool(), c.f64());
        c.fmt_i32 = c.ext_fn("rs_fmt_i32", &[p, p, i32t], i32t, false);
        c.fmt_u32 = c.ext_fn("rs_fmt_u32", &[p, p, u32t], i32t, false);
        c.fmt_i64 = c.ext_fn("rs_fmt_i64", &[p, p, i64t], i32t, false);
        c.fmt_u64 = c.ext_fn("rs_fmt_u64", &[p, p, u64t], i32t, false);
        c.fmt_bool = c.ext_fn("rs_fmt_bool", &[p, p, b], i32t, false);
        c.fmt_f64 = c.ext_fn("rs_fmt_f64", &[p, p, f64t], i32t, false);
        c.fmt_str = c.ext_fn("rs_fmt_str", &[p, p, s], i32t, false);
        c
    }

    pub fn sy(&self) -> &Interner {
        &self.sy
    }
    pub fn int(&mut self, i: IntTy) -> TyId {
        self.tcx.intern(TyKind::Int(i))
    }
    pub fn bool(&mut self) -> TyId {
        self.tcx.intern(TyKind::Bool)
    }
    pub fn f64(&mut self) -> TyId {
        self.tcx.intern(TyKind::Float(FloatTy::F64))
    }
    pub fn unit(&mut self) -> TyId {
        self.tcx.unit()
    }
    pub fn ptr_u8(&mut self) -> TyId {
        let u8t = self.int(IntTy::U8);
        self.tcx.intern(TyKind::RawPtr(Mutbl::Mut, u8t))
    }
    pub fn str_ref(&mut self) -> TyId {
        let s = self.tcx.intern(TyKind::Str);
        self.tcx.intern(TyKind::Ref(Mutbl::Not, s))
    }
    pub fn tuple(&mut self, ts: &[TyId]) -> TyId {
        self.tcx.intern(TyKind::Tuple(ts.to_vec()))
    }
    pub fn sym(&mut self, s: &str) -> Sym {
        self.sy.intern(s.as_bytes())
    }

    pub fn ext_fn(&mut self, name: &str, params: &[TyId], ret: TyId, diverges: bool) -> FnId {
        self.add_fn(name, FnKind::Extern, params, ret, diverges)
    }
    pub fn local_fn(&mut self, name: &str, params: &[TyId], ret: TyId) -> FnId {
        self.add_fn(name, FnKind::Local, params, ret, false)
    }
    fn add_fn(&mut self, name: &str, kind: FnKind, params: &[TyId], ret: TyId, diverges: bool) -> FnId {
        let name_sym = self.sym(name);
        self.tcx.fns.push(FnDef {
            name: name_sym,
            symbol: String::from(name),
            kind,
            params: params.to_vec(),
            ret,
            diverges,
            regions: None,
            span: Sp::default(),
            file: FileId(0),
            generics: 0, copy_params: 0, instance_of: None,
        });
        FnId(self.tcx.fns.len() as u32 - 1)
    }

    /// An enum (or struct, one variant) with the given variants' fields.
    pub fn adt(&mut self, name: &str, kind: AdtKind, vs: &[(i64, &[TyId])]) -> TyId {
        let n = self.sym(name);
        let variants = vs
            .iter()
            .map(|(d, fs)| VariantDef { name: n, fields: fs.iter().map(|&ty| FieldDef { name: None, ty }).collect(), discr: *d })
            .collect();
        self.tcx.adts.push(AdtDef { name: n, kind, variants, is_copy: true, has_drop: false, drop_fn: None, span: Sp::default(), file: FileId(0), generics: 0, repr: 0 });
        let a = AdtId(self.tcx.adts.len() as u32 - 1);
        self.tcx.intern(TyKind::Adt(a, Vec::new()))
    }

    /// A closure of `parent` with these upvars (types in the parent's
    /// generics): its id; the body is set later ([`Crate::closure_body`]),
    /// since the body's `_1` needs the closure's type.
    pub fn closure(&mut self, parent: FnId, kind: ClosureKind, upvars: &[(TyId, CaptureKind)]) -> ClosureId {
        let upvars = upvars.iter().map(|&(ty, kind)| Upvar { ty, kind, span: Sp::default() }).collect();
        self.tcx.closures.push(ClosureDef { parent, body: FnId(u32::MAX), kind, upvars, pending: false });
        ClosureId(self.tcx.closures.len() as u32 - 1)
    }
    /// The body fn of closure `c`, as `TyKind::Closure(c, args)` called
    /// with its kind's environment (`&Env`, `&mut Env`, `Env`), then
    /// `params`: (the fn, the environment's type).
    pub fn closure_body(&mut self, c: ClosureId, args: &[TyId], params: &[TyId], ret: TyId) -> (FnId, TyId) {
        let env = self.tcx.intern(TyKind::Closure(c, args.to_vec()));
        let e = match self.tcx.closures[c.0 as usize].kind {
            ClosureKind::Fn => self.tcx.intern(TyKind::Ref(Mutbl::Not, env)),
            ClosureKind::FnMut => self.tcx.intern(TyKind::Ref(Mutbl::Mut, env)),
            ClosureKind::FnOnce => env,
        };
        let mut ps = alloc::vec![e];
        ps.extend_from_slice(params);
        let f = self.local_fn(&alloc::format!("rs.closure.{}", c.0), &ps, ret);
        self.tcx.closures[c.0 as usize].body = f;
        (f, env)
    }

    pub fn str_const(&mut self, s: &str) -> Operand {
        let d = self.tcx.add_data(DataDef::Bytes(s.as_bytes().to_vec()));
        let t = self.str_ref();
        Operand::Const(Const { ty: t, kind: ConstKind::Str(d) })
    }
    pub fn data_addr(&mut self, d: DataId) -> Operand {
        let t = self.ptr_u8();
        Operand::Const(Const { ty: t, kind: ConstKind::DataAddr(d) })
    }

    /// The span of the first `pat` in the source.
    pub fn span(&self, pat: &str) -> Sp {
        let s = core::str::from_utf8(&self.src).unwrap();
        let lo = s.find(pat).unwrap_or_else(|| panic!("{:?} not in the source", pat)) as u32;
        Sp { lo, hi: lo + pat.len() as u32 }
    }

    /// `rs_user_main` wrapping `main`: calls it, returns 0.
    pub fn entry(&mut self, main: FnId) {
        let i32t = self.int(IntTy::I32);
        let unit = self.unit();
        let e = self.local_fn("rs_user_main", &[], i32t);
        self.tcx.lang.entry = Some(e);
        self.tcx.lang.main = Some(main);
        let mut f = Fb::new(self, e);
        let r = f.tmp(unit);
        let b0 = f.bb();
        let b1 = f.call(b0, Callee::Fn(main), alloc::vec![], Place::local(r));
        f.set(b1, Place::local(RETURN_PLACE), Rvalue::Use(ci(i32t, 0)));
        f.ret(b1);
        f.finish(self);
    }
}

pub fn cp(l: Local) -> Operand {
    Operand::Copy(Place::local(l))
}
pub fn mv(l: Local) -> Operand {
    Operand::Move(Place::local(l))
}
pub fn ci(ty: TyId, v: u64) -> Operand {
    Operand::Const(Const { ty, kind: ConstKind::Int(v) })
}
pub fn cf(ty: TyId, v: f64) -> Operand {
    Operand::Const(Const { ty, kind: ConstKind::Float(v.to_bits()) })
}
pub fn pl(l: Local) -> Place {
    Place::local(l)
}
pub fn field(l: Local, n: u32) -> Place {
    Place { local: l, proj: alloc::vec![Proj::Field(n)] }
}

/// One body under construction.
pub struct Fb {
    pub func: FnId,
    pub locals: Vec<LocalDecl>,
    pub blocks: Vec<(Vec<Stmt>, Option<Terminator>)>,
    pub arg_count: u32,
    pub span: Sp,
}

impl Fb {
    pub fn new(c: &Crate, func: FnId) -> Fb {
        let d = c.tcx.func(func);
        let mut locals = Vec::new();
        let decl = |ty, kind| LocalDecl { ty, kind, mutable: true, name: None, span: Sp::default() };
        locals.push(decl(d.ret, LocalKind::ReturnPlace));
        for &p in &d.params {
            locals.push(decl(p, LocalKind::Arg));
        }
        Fb { func, locals, blocks: Vec::new(), arg_count: d.params.len() as u32, span: Sp::default() }
    }
    pub fn arg(&self, i: u32) -> Local {
        Local(i + 1)
    }
    pub fn tmp(&mut self, ty: TyId) -> Local {
        self.locals.push(LocalDecl { ty, kind: LocalKind::Temp, mutable: true, name: None, span: Sp::default() });
        Local(self.locals.len() as u32 - 1)
    }
    pub fn bb(&mut self) -> Bb {
        self.blocks.push((Vec::new(), None));
        Bb(self.blocks.len() as u32 - 1)
    }
    pub fn set(&mut self, b: Bb, p: Place, rv: Rvalue) {
        self.blocks[b.0 as usize].0.push(Stmt { kind: StmtKind::Assign(p, rv), span: self.span });
    }
    pub fn stmt(&mut self, b: Bb, k: StmtKind) {
        self.blocks[b.0 as usize].0.push(Stmt { kind: k, span: self.span });
    }
    pub fn term(&mut self, b: Bb, kind: TermKind, span: Sp) {
        self.blocks[b.0 as usize].1 = Some(Terminator { kind, span });
    }
    pub fn goto(&mut self, b: Bb, to: Bb) {
        self.term(b, TermKind::Goto(to), Sp::default());
    }
    pub fn ret(&mut self, b: Bb) {
        self.term(b, TermKind::Return, Sp::default());
    }
    /// A call in `b` returning to a new block: that block.
    pub fn call(&mut self, b: Bb, func: Callee, args: Vec<Operand>, dest: Place) -> Bb {
        let next = self.bb();
        self.term(b, TermKind::Call { func, args, dest, target: Some(next) }, Sp::default());
        next
    }
    /// `p = a op b` checked, then the assert at `span`: the next block.
    pub fn checked(&mut self, c: &mut Crate, b: Bb, p: Place, op: BinOp, x: Operand, y: Operand, ty: TyId, span: Sp) -> Bb {
        let bt = c.bool();
        let tt = c.tuple(&[ty, bt]);
        let t = self.tmp(tt);
        self.set(b, pl(t), Rvalue::CheckedBinOp(op, x, y));
        let next = self.bb();
        self.term(
            b,
            TermKind::Assert {
                cond: Operand::Move(field(t, 1)),
                expected: false,
                msg: AssertKind::Overflow(op),
                target: next,
            },
            span,
        );
        self.set(next, p, Rvalue::Use(Operand::Move(field(t, 0))));
        next
    }

    pub fn print(&mut self, c: &mut Crate, b: Bb, s: &str) -> Bb {
        let i32t = c.int(IntTy::I32);
        let r = self.tmp(i32t);
        let out = c.data_addr(c.stdout);
        let s = c.str_const(s);
        self.call(b, Callee::Fn(c.rs_write), alloc::vec![out, s], pl(r))
    }
    /// fmt(&rs_stdout, &rs_spec_display, v), then "\n".
    pub fn print_with(&mut self, c: &mut Crate, b: Bb, fmt: FnId, v: Operand) -> Bb {
        let i32t = c.int(IntTy::I32);
        let r = self.tmp(i32t);
        let out = c.data_addr(c.stdout);
        let spec = c.data_addr(c.display);
        let b = self.call(b, Callee::Fn(fmt), alloc::vec![out, spec, v], pl(r));
        self.print(c, b, "\n")
    }

    pub fn finish(self, c: &mut Crate) {
        let blocks = self
            .blocks
            .into_iter()
            .map(|(stmts, t)| Block { stmts, term: t.expect("a block without a terminator") })
            .collect();
        c.bodies.push(Body {
            func: self.func,
            file: FileId(0),
            span: self.span,
            arg_count: self.arg_count,
            locals: self.locals,
            blocks,
            box_frees: Vec::new(),
        });
    }
}
