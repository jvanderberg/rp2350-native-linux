//! Declarations of the runtime functions and data the IR calls, with the
//! signatures of runtime/rsrt.h: `FnKind::Extern` `FnDef`s, made on first
//! use. A C `(const char *p, size_t n)` pair is one `&str` parameter, and
//! runtime struct pointers are `*mut u8`/`*const u8` (ir/mod.rs header).

use alloc::string::String;
use alloc::vec::Vec;

use super::*;
use crate::ty::{FnDef, FnKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtFn {
    Write,
    FmtU32,
    FmtI8,
    FmtI16,
    FmtI32,
    FmtU64,
    FmtI64,
    FmtBool,
    FmtChar,
    FmtCharPad,
    FmtStr,
    FmtF32,
    FmtF64,
    FmtPad,
    FmtStrDbg,
    DbgStructBegin,
    DbgTupleBegin,
    DbgListBegin,
    DbgField,
    DbgEntry,
    DbgEnd,
    PanicStr,
    PanicBegin,
    PanicEnd,
    PanicAssert,
    PanicAssertEnd,
    PanicSliceOrder,
    PanicSliceEnd,
    PanicSliceStart,
    PanicStrSlice,
    PanicBounds,
    PanicOverflow,
    PanicUnwrapNone,
    PanicUnwrapErr,
    PanicUnwrapErrOk,
    PanicExpectErr,
    Alloc,
    Realloc,
    Dealloc,
    MainErr,
    Exit,
    StringSinkInit,
    /// G244: around a print!'s pieces
    OutLock,
    OutUnlock,
    /// An intrinsic from `Intr::Read` on: the runtime function of its name.
    Sys(super::stdsrc::Intr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtData {
    Stdout,
    Stderr,
    SpecDisplay,
    SpecDebug,
}

#[derive(Default)]
pub struct Rt {
    fns: Vec<(RtFn, FnId)>,
    data: Vec<(RtData, DataId)>,
    locs: Vec<(FileId, u32, u32, DataId)>,
    specs: Vec<(DataDef, DataId)>,
}

impl Sema {
    /// The fn-pointer type of an `rs_fmt_fn` (rsrt.h): `fn(*const u8, *mut u8) -> i32`.
    pub fn fmt_fn_ty(&mut self) -> TyId {
        let p = self.p;
        self.ty(TyKind::FnPtr(alloc::vec![p.ptr_c, p.ptr_m], p.i32_))
    }

    pub fn rt_fn(&mut self, f: RtFn) -> FnId {
        if let Some(&(_, id)) = self.rt.fns.iter().find(|(k, _)| *k == f) {
            return id;
        }
        let p = self.p;
        let (m, c, s, u32_, usz) = (p.ptr_m, p.ptr_c, p.str_ref, p.u32_, p.usize_);
        let ff = self.fmt_fn_ty();
        let (name, params, ret): (&str, Vec<TyId>, TyId) = match f {
            RtFn::Write => ("rs_write", alloc::vec![m, s], p.i32_),
            RtFn::FmtU32 => ("rs_fmt_u32", alloc::vec![m, c, u32_], p.i32_),
            RtFn::FmtI8 => ("rs_fmt_i8", alloc::vec![m, c, p.i32_], p.i32_),
            RtFn::FmtI16 => ("rs_fmt_i16", alloc::vec![m, c, p.i32_], p.i32_),
            RtFn::FmtI32 => ("rs_fmt_i32", alloc::vec![m, c, p.i32_], p.i32_),
            RtFn::FmtU64 => ("rs_fmt_u64", alloc::vec![m, c, p.u64_], p.i32_),
            RtFn::FmtI64 => ("rs_fmt_i64", alloc::vec![m, c, p.i64_], p.i32_),
            RtFn::FmtBool => ("rs_fmt_bool", alloc::vec![m, c, u32_], p.i32_),
            RtFn::FmtChar => ("rs_fmt_char", alloc::vec![m, c, u32_], p.i32_),
            RtFn::FmtCharPad => ("rs_fmt_char_pad", alloc::vec![m, c, u32_], p.i32_),
            RtFn::FmtStr => ("rs_fmt_str", alloc::vec![m, c, s], p.i32_),
            RtFn::FmtF32 => ("rs_fmt_f32", alloc::vec![m, c, p.f32_], p.i32_),
            RtFn::FmtF64 => ("rs_fmt_f64", alloc::vec![m, c, p.f64_], p.i32_),
            RtFn::FmtPad => ("rs_fmt_pad", alloc::vec![m, s], p.i32_),
            RtFn::FmtStrDbg => ("rs_fmt_str_dbg", alloc::vec![m, s], p.i32_),
            RtFn::DbgStructBegin => ("rs_dbg_struct_begin", alloc::vec![m, m, s], p.unit),
            RtFn::DbgTupleBegin => ("rs_dbg_tuple_begin", alloc::vec![m, m, s], p.unit),
            RtFn::DbgListBegin => ("rs_dbg_list_begin", alloc::vec![m, m], p.unit),
            RtFn::DbgField => ("rs_dbg_field", alloc::vec![m, s], m),
            RtFn::DbgEntry => ("rs_dbg_entry", alloc::vec![m], m),
            RtFn::DbgEnd => ("rs_dbg_end", alloc::vec![m], p.i32_),
            RtFn::PanicStr => ("rs_panic_str", alloc::vec![s, c], p.never),
            RtFn::PanicBegin => ("rs_panic_begin", alloc::vec![c], m),
            RtFn::PanicEnd => ("rs_panic_end", Vec::new(), p.never),
            RtFn::PanicAssert => ("rs_panic_assert", alloc::vec![u32_, c, ff, c, ff, c], p.never),
            RtFn::PanicAssertEnd => ("rs_panic_assert_end", alloc::vec![c, ff, c, ff], p.never),
            RtFn::PanicSliceOrder => ("rs_panic_slice_order", alloc::vec![usz, usz, c], p.never),
            RtFn::PanicSliceEnd => ("rs_panic_slice_end", alloc::vec![usz, usz, c], p.never),
            RtFn::PanicSliceStart => ("rs_panic_slice_start", alloc::vec![usz, usz, c], p.never),
            RtFn::PanicStrSlice => ("rs_panic_str_slice", alloc::vec![s, usz, usz, c], p.never),
            RtFn::PanicBounds => ("rs_panic_bounds", alloc::vec![usz, usz, c], p.never),
            RtFn::PanicOverflow => ("rs_panic_overflow", alloc::vec![u32_, c], p.never),
            RtFn::PanicUnwrapNone => ("rs_panic_unwrap_none", alloc::vec![c], p.never),
            RtFn::PanicUnwrapErr => ("rs_panic_unwrap_err", alloc::vec![c, ff, c], p.never),
            RtFn::PanicUnwrapErrOk => ("rs_panic_unwrap_err_ok", alloc::vec![c, ff, c], p.never),
            RtFn::PanicExpectErr => ("rs_panic_expect_err", alloc::vec![s, c, ff, c], p.never),
            RtFn::Alloc => ("rs_alloc", alloc::vec![usz, usz], m),
            RtFn::Realloc => ("rs_realloc", alloc::vec![m, usz, usz, usz], m),
            RtFn::Dealloc => ("rs_dealloc", alloc::vec![m, usz, usz], p.unit),
            RtFn::MainErr => ("rs_main_err", alloc::vec![c, ff], p.never),
            RtFn::Exit => ("rs_exit", alloc::vec![p.i32_], p.never),
            RtFn::StringSinkInit => ("rs_string_sink_init", alloc::vec![m, m], p.unit),
            RtFn::OutLock => ("rs_out_lock", Vec::new(), p.unit),
            RtFn::OutUnlock => ("rs_out_unlock", Vec::new(), p.unit),
            RtFn::Sys(_) => unreachable!("rt_sys"),
        };
        self.rt_decl(f, name, params, ret)
    }

    /// The runtime function of intrinsic `k` (contract 3.5.2), with the
    /// intrinsic's own signature `params -> ret`.
    pub fn rt_sys(&mut self, k: super::stdsrc::Intr, params: Vec<TyId>, ret: TyId) -> FnId {
        if let Some(&(_, id)) = self.rt.fns.iter().find(|(x, _)| *x == RtFn::Sys(k)) {
            return id;
        }
        let name = super::stdsrc::SYS_NAMES[k as usize - super::stdsrc::Intr::Read as usize];
        self.rt_decl(RtFn::Sys(k), name, params, ret)
    }

    fn rt_decl(&mut self, f: RtFn, name: &str, params: Vec<TyId>, ret: TyId) -> FnId {
        let p = self.p;
        // std's own (imported from std.rmeta), under the same symbol
        if let Some(i) = self.std_lib.as_ref().and_then(|_| self.tcx.fns.lib_find(name).filter(|g| self.tcx.func(*g).kind == FnKind::Extern).map(|g| g.0 as usize)) {
            let id = FnId(i as u32);
            self.rt.fns.push((f, id));
            return id;
        }
        let sym = self.sy.intern(name.as_bytes());
        let symbol = self.unique_symbol(name);
        let regions = fresh_regions(&self.tcx, &params, ret);
        self.tcx.fns.push(FnDef {
            name: sym,
            symbol,
            kind: FnKind::Extern,
            params,
            ret,
            diverges: ret == p.never,
            regions,
            span: Sp::default(),
            file: FileId(0),
            generics: 0, copy_params: 0, instance_of: None,
        });
        self.fninfo.push(FnInfo { src: FnSrc::Extern, body: None, file: FileId(0), scope: self.prelude, params: Vec::new(), self_ty: None, lts: None, parent_generics: 0, bounds: Vec::new() });
        let id = FnId(self.tcx.fns.len() as u32 - 1);
        self.rt.fns.push((f, id));
        id
    }

    pub fn rt_data(&mut self, d: RtData) -> DataId {
        if let Some(&(_, id)) = self.rt.data.iter().find(|(k, _)| *k == d) {
            return id;
        }
        let name = match d {
            RtData::Stdout => "rs_stdout",
            RtData::Stderr => "rs_stderr",
            RtData::SpecDisplay => "rs_spec_display",
            RtData::SpecDebug => "rs_spec_debug",
        };
        let id = self.tcx.add_data(DataDef::Extern(String::from(name)));
        self.rt.data.push((d, id));
        id
    }

    /// A panic location record for byte offset `at` of `file`.
    pub fn loc_data(&mut self, file: FileId, at: u32) -> DataId {
        let sf = &self.tcx.files[file.0 as usize];
        let src = &self.srcs[file.0 as usize];
        // (std.rmeta's files: their line starts, not their text; a
        // generic std body's instance calls a `#[track_caller]` impl)
        let (line, col) = if src.is_empty() {
            // (columns as bytes)
            let (l, start) = sf.line_of(at);
            (l + 1, at - start + 1)
        } else {
            sf.line_col(src, at)
        };
        if let Some(&(_, _, _, d)) = self.rt.locs.iter().find(|&&(f, l, c, _)| f == file && l == line && c == col) {
            return d;
        }
        let d = self.tcx.add_data(DataDef::Loc { file, line, col });
        self.rt.locs.push((file, line, col, d));
        d
    }

    /// G88: core's `impl Fn for fn items` call, the location rustc gives a
    /// `#[track_caller]` fn item called through the Fn traits: a file of
    /// that name without its source.
    pub fn fn_impl_loc(&mut self) -> DataId {
        const NAME: &str = "core/src/ops/function.rs";
        let file = match self.tcx.files.iter().position(|f| f.name == NAME) {
            Some(i) => FileId(i as u32),
            None => {
                self.tcx.files.push(crate::ty::SourceFile::new(String::from(NAME), &[]));
                self.srcs.push(Vec::new());
                FileId(self.tcx.files.len() as u32 - 1)
            }
        };
        if let Some(&(_, _, _, d)) = self.rt.locs.iter().find(|&&(f, ..)| f == file) {
            return d;
        }
        let d = self.tcx.add_data(DataDef::Loc { file, line: 79, col: 5 });
        self.rt.locs.push((file, 79, 5, d));
        d
    }

    /// A static `rs_spec`, shared between equal specs.
    pub fn spec_data(&mut self, def: DataDef) -> DataId {
        if let Some((_, d)) = self.rt.specs.iter().find(|(k, _)| spec_eq(k, &def)) {
            return *d;
        }
        let d = self.tcx.add_data(def.clone());
        self.rt.specs.push((def, d));
        d
    }
}

fn spec_eq(a: &DataDef, b: &DataDef) -> bool {
    match (a, b) {
        (
            DataDef::Spec { fill, width, precision, flags, align, ty },
            DataDef::Spec { fill: f2, width: w2, precision: p2, flags: fl2, align: a2, ty: t2 },
        ) => fill == f2 && width == w2 && precision == p2 && flags == fl2 && align == a2 && ty == t2,
        _ => false,
    }
}

/// Regions for a function with no lifetimes in its source (the runtime's,
/// synthesized ones): each reference in the params a fresh, unrelated
/// lifetime; references in the result `'static`. None if there are none.
pub fn fresh_regions(tcx: &crate::ty::Tcx, params: &[TyId], ret: TyId) -> Option<crate::ty::SigRegions> {
    fn walk(tcx: &crate::ty::Tcx, t: TyId, count: &mut u32, refs: &mut Vec<u32>, output: bool) {
        match tcx.kind(t) {
            TyKind::Ref(_, x) => {
                if output {
                    refs.push(0);
                } else {
                    *count += 1;
                    refs.push(*count);
                }
                // `&'a dyn Tr`: 'a (3.4.8)
                match tcx.kind(*x) {
                    TyKind::Dyn(..) => refs.push(*refs.last().unwrap_or(&0)),
                    _ => walk(tcx, *x, count, refs, output),
                }
            }
            // `'static` in the result; an input's a fresh one (G127: drop
            // glue of `Vec<Box<dyn FnMut() + 'a>>`, 3.4.8)
            TyKind::Dyn(..) if output => refs.push(0),
            TyKind::Dyn(..) => {
                *count += 1;
                refs.push(*count);
            }
            TyKind::RawPtr(_, x) | TyKind::Array(x, _) | TyKind::Slice(x) => walk(tcx, *x, count, refs, output),
            TyKind::Tuple(ts) => {
                for &x in ts.iter() {
                    walk(tcx, x, count, refs, output);
                }
            }
            TyKind::Adt(a, ts) => {
                for _ in 0..tcx.adt_regions(*a).map(|r| r.count).unwrap_or(0) {
                    if output {
                        refs.push(0);
                    } else {
                        *count += 1;
                        refs.push(*count);
                    }
                }
                for &x in ts.iter() {
                    walk(tcx, x, count, refs, output);
                }
            }
            _ => {}
        }
    }
    let mut count = 0;
    let mut refs = Vec::new();
    for &p in params {
        walk(tcx, p, &mut count, &mut refs, false);
    }
    walk(tcx, ret, &mut count, &mut refs, true);
    if refs.is_empty() {
        None
    } else {
        Some(crate::ty::SigRegions { count, refs, bounds: Vec::new(), elided: Vec::new(), param_bounds: Vec::new(), self_ty: None })
    }
}
