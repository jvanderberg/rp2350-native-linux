//! The pretty-printer: an AST back to Rust source. It keeps the source's
//! parentheses (`Paren` nodes) and copies literals, macro tokens, doc
//! comments and lazy bodies from the source text, so re-parsing what it
//! prints gives the same tree (the round-trip tests check that).
//! Comments other than doc comments are lost.

use alloc::string::String;

use super::ast::*;
use super::intern::{sym, Interner, Sym};
use super::token::{is_keyword_text, Token, T};
use super::ParsedFile;

pub struct Printer {
    pub out: String,
    ind: usize,
}

/// Prints a whole file.
pub fn print_file(a: &Ast, sy: &Interner, src: &[u8], pf: &ParsedFile) -> String {
    let mut p = Printer { out: String::new(), ind: 0 };
    p.attrs(a, sy, src, pf.attrs);
    for &it in a.list(pf.items) {
        p.item(a, sy, src, it);
        p.nl();
    }
    p.out
}

/// Prints one expression (for tests and debugging).
pub fn print_expr(a: &Ast, sy: &Interner, src: &[u8], e: ExprId) -> String {
    let mut p = Printer { out: String::new(), ind: 0 };
    p.expr(a, sy, src, e);
    p.out
}

fn text(src: &[u8], sp: Sp) -> &str {
    let lo = (sp.lo as usize).min(src.len());
    let hi = (sp.hi as usize).min(src.len()).max(lo);
    core::str::from_utf8(&src[lo..hi]).unwrap_or("?")
}

pub fn push_u32(out: &mut String, mut n: u32) {
    let mut b = [0u8; 10];
    let mut i = b.len();
    loop {
        i -= 1;
        b[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.push_str(core::str::from_utf8(&b[i..]).unwrap_or("0"));
}

fn binop(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::BitXor => "^",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::Eq => "==",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Ne => "!=",
        BinOp::Ge => ">=",
        BinOp::Gt => ">",
    }
}

impl Printer {
    fn w(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn nl(&mut self) {
        self.out.push('\n');
        for _ in 0..self.ind {
            self.out.push_str("    ");
        }
    }

    fn name(&mut self, sy: &Interner, s: Sym) {
        let t = sy.get(s);
        let path_kw = s == sym::SELF_LOWER || s == sym::SELF_UPPER || s == sym::SUPER || s == sym::CRATE;
        if !path_kw && t != b"_" && t.first() != Some(&b'\'') && is_keyword_text(t) {
            self.w("r#");
        }
        self.w(sy.str(s));
    }

    fn mutbl(&mut self, m: Mutability) {
        if m == Mutability::Mut {
            self.w("mut ");
        }
    }

    // ------------------------------------------------------------ attributes, tokens

    fn attrs(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<Attr>) {
        for at in a.list(l) {
            self.attr(a, sy, src, at);
            self.nl();
        }
    }

    fn attr(&mut self, a: &Ast, sy: &Interner, src: &[u8], at: &Attr) {
        match at.kind {
            AttrKind::Doc => self.w(text(src, at.sp)),
            AttrKind::Normal { path, args, .. } => {
                self.w(if at.inner { "#![" } else { "#[" });
                self.path(a, sy, src, path);
                match args {
                    AttrArgs::Empty => {}
                    AttrArgs::Delim(d, toks) => self.delimited(a, src, d, toks),
                    AttrArgs::Eq(e) => {
                        self.w(" = ");
                        self.expr(a, sy, src, e);
                    }
                }
                self.w("]");
            }
        }
    }

    fn delimited(&mut self, a: &Ast, src: &[u8], d: Delim, toks: List<Token>) {
        let (o, c) = match d {
            Delim::Paren => ("(", ")"),
            Delim::Bracket => ("[", "]"),
            Delim::Brace => ("{", "}"),
        };
        self.w(o);
        let mut first = true;
        for t in a.list(toks) {
            if !first {
                self.w(" ");
            }
            first = false;
            self.w(text(src, Sp { lo: t.lo, hi: t.hi }));
            if (t.kind == T::DocOuter || t.kind == T::DocInner) && src.get(t.lo as usize + 2) != Some(&b'*') {
                self.nl();
            }
        }
        self.w(c);
    }

    fn mac(&mut self, a: &Ast, sy: &Interner, src: &[u8], m: MacroId) {
        let mc = a[m];
        self.path(a, sy, src, mc.path);
        self.w("!");
        self.delimited(a, src, mc.delim, mc.tokens);
    }

    // ------------------------------------------------------------ paths and types

    fn path(&mut self, a: &Ast, sy: &Interner, src: &[u8], p: PathId) {
        let path = a[p];
        let segs = a.list(path.segs);
        let mut i = 0;
        if let Some(q) = path.qself {
            self.w("<");
            self.ty(a, sy, src, q);
            if path.qpos > 0 {
                self.w(" as ");
                while i < path.qpos as usize {
                    if i > 0 {
                        self.w("::");
                    }
                    self.seg(a, sy, src, &segs[i]);
                    i += 1;
                }
            }
            self.w(">::");
        } else if path.global {
            self.w("::");
        }
        let start = i;
        while i < segs.len() {
            if i > start {
                self.w("::");
            }
            self.seg(a, sy, src, &segs[i]);
            i += 1;
        }
    }

    fn seg(&mut self, a: &Ast, sy: &Interner, src: &[u8], s: &PathSeg) {
        self.name(sy, s.name);
        if let Some(g) = s.args {
            self.generic_args(a, sy, src, g, true);
        }
    }

    fn generic_args(&mut self, a: &Ast, sy: &Interner, src: &[u8], g: GenericArgsId, turbofish: bool) {
        match a[g] {
            GenericArgs::Angle(l) => {
                self.w(if turbofish { "::<" } else { "<" });
                let mut first = true;
                for arg in a.list(l) {
                    if !first {
                        self.w(", ");
                    }
                    first = false;
                    match *arg {
                        GenericArg::Lifetime(s) => self.w(sy.str(s)),
                        GenericArg::Type(t) => self.ty(a, sy, src, t),
                        GenericArg::Const(e) => self.expr(a, sy, src, e),
                        GenericArg::Binding(n, t) => {
                            self.name(sy, n);
                            self.w(" = ");
                            self.ty(a, sy, src, t);
                        }
                        GenericArg::Constraint(n, b) => {
                            self.name(sy, n);
                            self.w(": ");
                            self.bounds(a, sy, src, b);
                        }
                    }
                }
                self.w(">");
            }
            GenericArgs::Paren(l, ret) => {
                self.w("(");
                self.ty_list(a, sy, src, l);
                self.w(")");
                if let Some(r) = ret {
                    self.w(" -> ");
                    self.ty(a, sy, src, r);
                }
            }
        }
    }

    fn ty_list(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<TyId>) {
        let mut first = true;
        for &t in a.list(l) {
            if !first {
                self.w(", ");
            }
            first = false;
            self.ty(a, sy, src, t);
        }
    }

    fn bounds(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<Bound>) {
        let mut first = true;
        for b in a.list(l) {
            if !first {
                self.w(" + ");
            }
            first = false;
            match *b {
                Bound::Lifetime(s) => self.w(sy.str(s)),
                Bound::Trait(hr, maybe, p) => {
                    if !hr.is_empty() {
                        self.w("for");
                        self.generic_params(a, sy, src, hr);
                        self.w(" ");
                    }
                    if maybe {
                        self.w("?");
                    }
                    self.path(a, sy, src, p);
                }
            }
        }
    }

    pub fn ty(&mut self, a: &Ast, sy: &Interner, src: &[u8], t: TyId) {
        match a[t].kind {
            TyKind::Path(p) => self.path(a, sy, src, p),
            TyKind::Ref(lt, m, inner) => {
                self.w("&");
                if let Some(l) = lt {
                    self.w(sy.str(l));
                    self.w(" ");
                }
                self.mutbl(m);
                self.ty(a, sy, src, inner);
            }
            TyKind::Ptr(m, inner) => {
                self.w(if m == Mutability::Mut { "*mut " } else { "*const " });
                self.ty(a, sy, src, inner);
            }
            TyKind::Slice(e) => {
                self.w("[");
                self.ty(a, sy, src, e);
                self.w("]");
            }
            TyKind::Array(e, n) => {
                self.w("[");
                self.ty(a, sy, src, e);
                self.w("; ");
                self.expr(a, sy, src, n);
                self.w("]");
            }
            TyKind::Tuple(l) => {
                self.w("(");
                self.ty_list(a, sy, src, l);
                if l.len == 1 {
                    self.w(",");
                }
                self.w(")");
            }
            TyKind::Never => self.w("!"),
            TyKind::Infer => self.w("_"),
            TyKind::Fn(f) => {
                let f = a[f];
                if !f.hr.is_empty() {
                    self.w("for");
                    self.generic_params(a, sy, src, f.hr);
                    self.w(" ");
                }
                if f.is_unsafe {
                    self.w("unsafe ");
                }
                self.abi(sy, f.abi);
                self.w("fn(");
                self.ty_list(a, sy, src, f.params);
                if f.variadic {
                    self.w(if f.params.is_empty() { "..." } else { ", ..." });
                }
                self.w(")");
                if let Some(r) = f.ret {
                    self.w(" -> ");
                    self.ty(a, sy, src, r);
                }
            }
            TyKind::TraitObject(b) => {
                self.w("dyn ");
                self.bounds(a, sy, src, b);
            }
            TyKind::ImplTrait(b) => {
                self.w("impl ");
                self.bounds(a, sy, src, b);
            }
            TyKind::Paren(inner) => {
                self.w("(");
                self.ty(a, sy, src, inner);
                self.w(")");
            }
            TyKind::Macro(m) => self.mac(a, sy, src, m),
            TyKind::Err => self.w("_"),
        }
    }

    fn abi(&mut self, sy: &Interner, abi: Option<Sym>) {
        if let Some(s) = abi {
            self.w("extern \"");
            self.w(sy.str(s));
            self.w("\" ");
        }
    }

    fn generic_params(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<GenericParam>) {
        if l.is_empty() {
            return;
        }
        self.w("<");
        let mut first = true;
        for gp in a.list(l) {
            if !first {
                self.w(", ");
            }
            first = false;
            match gp.kind {
                GenericParamKind::Lifetime(b) => {
                    self.w(sy.str(gp.name));
                    if !b.is_empty() {
                        self.w(": ");
                        self.bounds(a, sy, src, b);
                    }
                }
                GenericParamKind::Type(b, d) => {
                    self.name(sy, gp.name);
                    if !b.is_empty() {
                        self.w(": ");
                        self.bounds(a, sy, src, b);
                    }
                    if let Some(d) = d {
                        self.w(" = ");
                        self.ty(a, sy, src, d);
                    }
                }
                GenericParamKind::Const(t, d) => {
                    self.w("const ");
                    self.name(sy, gp.name);
                    self.w(": ");
                    self.ty(a, sy, src, t);
                    if let Some(d) = d {
                        self.w(" = ");
                        self.expr(a, sy, src, d);
                    }
                }
            }
        }
        self.w(">");
    }

    fn where_clause(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<WherePred>) {
        if l.is_empty() {
            return;
        }
        self.w(" where ");
        let mut first = true;
        for wp in a.list(l) {
            if !first {
                self.w(", ");
            }
            first = false;
            match *wp {
                WherePred::Bound(hr, t, b, _) => {
                    if !hr.is_empty() {
                        self.w("for");
                        self.generic_params(a, sy, src, hr);
                        self.w(" ");
                    }
                    self.ty(a, sy, src, t);
                    self.w(":");
                    if !b.is_empty() {
                        self.w(" ");
                        self.bounds(a, sy, src, b);
                    }
                }
                WherePred::Lifetime(n, b, _) => {
                    self.w(sy.str(n));
                    self.w(":");
                    if !b.is_empty() {
                        self.w(" ");
                        self.bounds(a, sy, src, b);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ items

    fn vis(&mut self, a: &Ast, sy: &Interner, src: &[u8], v: Vis) {
        match v {
            Vis::Inherited => {}
            Vis::Pub => self.w("pub "),
            Vis::Crate => self.w("pub(crate) "),
            Vis::Super => self.w("pub(super) "),
            Vis::SelfMod => self.w("pub(self) "),
            Vis::In(p) => {
                self.w("pub(in ");
                self.path(a, sy, src, p);
                self.w(") ");
            }
        }
    }

    fn body(&mut self, a: &Ast, sy: &Interner, src: &[u8], b: BodyId) {
        match a[b] {
            Body::Lazy(sp) => self.w(text(src, sp)),
            Body::Parsed(e) => self.expr(a, sy, src, e),
        }
    }

    pub fn item(&mut self, a: &Ast, sy: &Interner, src: &[u8], id: ItemId) {
        let it = a[id];
        // inner attributes go inside the braces
        let mut inner = false;
        for at in a.list(it.attrs) {
            if at.inner {
                inner = true;
            } else {
                self.attr(a, sy, src, at);
                self.nl();
            }
        }
        self.vis(a, sy, src, it.vis);
        let name = it.name.unwrap_or(sym::UNDERSCORE);
        match it.kind {
            ItemKind::Fn(f) => {
                let f = a[f];
                if f.quals.is_const {
                    self.w("const ");
                }
                if f.quals.is_async {
                    self.w("async ");
                }
                if f.quals.is_unsafe {
                    self.w("unsafe ");
                }
                self.abi(sy, f.quals.abi);
                self.w("fn ");
                self.name(sy, name);
                self.generic_params(a, sy, src, a.generics(f.generics).params);
                self.w("(");
                let mut first = true;
                if let Some(sp) = f.self_param {
                    first = false;
                    match sp.kind {
                        SelfKind::Value => {
                            self.mutbl(sp.mutbl);
                            self.w("self");
                        }
                        SelfKind::Ref(lt, m) => {
                            self.w("&");
                            if let Some(l) = lt {
                                self.w(sy.str(l));
                                self.w(" ");
                            }
                            self.mutbl(m);
                            self.w("self");
                        }
                        SelfKind::Explicit(t) => {
                            self.mutbl(sp.mutbl);
                            self.w("self: ");
                            self.ty(a, sy, src, t);
                        }
                    }
                }
                for p in a.list(f.params) {
                    if !first {
                        self.w(", ");
                    }
                    first = false;
                    self.attrs_inline(a, sy, src, p.attrs);
                    self.pat(a, sy, src, p.pat);
                    self.w(": ");
                    self.ty(a, sy, src, p.ty);
                }
                if f.variadic {
                    self.w(if first { "..." } else { ", ..." });
                }
                self.w(")");
                if let Some(r) = f.ret {
                    self.w(" -> ");
                    self.ty(a, sy, src, r);
                }
                self.where_clause(a, sy, src, a.generics(f.generics).preds);
                match f.body {
                    Some(b) => {
                        self.w(" ");
                        self.body(a, sy, src, b);
                    }
                    None => self.w(";"),
                }
            }
            ItemKind::Struct(g, d) | ItemKind::Union(g, d) => {
                self.w(if matches!(it.kind, ItemKind::Union(..)) { "union " } else { "struct " });
                self.name(sy, name);
                self.generic_params(a, sy, src, a.generics(g).params);
                match d {
                    VariantData::Named(_) => {
                        self.where_clause(a, sy, src, a.generics(g).preds);
                        self.w(" ");
                        self.variant_data(a, sy, src, d);
                    }
                    VariantData::Tuple(_) => {
                        self.variant_data(a, sy, src, d);
                        self.where_clause(a, sy, src, a.generics(g).preds);
                        self.w(";");
                    }
                    VariantData::Unit => {
                        self.where_clause(a, sy, src, a.generics(g).preds);
                        self.w(";");
                    }
                }
            }
            ItemKind::Enum(g, vs) => {
                self.w("enum ");
                self.name(sy, name);
                self.generic_params(a, sy, src, a.generics(g).params);
                self.where_clause(a, sy, src, a.generics(g).preds);
                self.w(" {");
                self.ind += 1;
                for v in a.list(vs) {
                    self.nl();
                    self.attrs_inline(a, sy, src, v.attrs);
                    self.name(sy, v.name);
                    self.variant_data(a, sy, src, v.data);
                    if let Some(e) = v.disc {
                        self.w(" = ");
                        self.expr(a, sy, src, e);
                    }
                    self.w(",");
                }
                self.ind -= 1;
                self.nl();
                self.w("}");
            }
            ItemKind::Trait(t) => {
                let t = a[t];
                if t.is_unsafe {
                    self.w("unsafe ");
                }
                if t.is_auto {
                    self.w("auto ");
                }
                self.w("trait ");
                self.name(sy, name);
                self.generic_params(a, sy, src, a.generics(t.generics).params);
                if !t.supertraits.is_empty() {
                    self.w(": ");
                    self.bounds(a, sy, src, t.supertraits);
                }
                self.where_clause(a, sy, src, a.generics(t.generics).preds);
                self.item_block(a, sy, src, it.attrs, inner, t.items);
            }
            ItemKind::Impl(i) => {
                let i = a[i];
                if i.is_unsafe {
                    self.w("unsafe ");
                }
                self.w("impl");
                self.generic_params(a, sy, src, a.generics(i.generics).params);
                self.w(" ");
                if i.negative {
                    self.w("!");
                }
                if let Some(tr) = i.trait_ref {
                    self.path(a, sy, src, tr);
                    self.w(" for ");
                }
                self.ty(a, sy, src, i.self_ty);
                self.where_clause(a, sy, src, a.generics(i.generics).preds);
                self.item_block(a, sy, src, it.attrs, inner, i.items);
            }
            ItemKind::TypeAlias(t) => {
                let t = a[t];
                self.w("type ");
                self.name(sy, name);
                self.generic_params(a, sy, src, a.generics(t.generics).params);
                if !t.bounds.is_empty() {
                    self.w(": ");
                    self.bounds(a, sy, src, t.bounds);
                }
                self.where_clause(a, sy, src, a.generics(t.generics).preds);
                if let Some(ty) = t.ty {
                    self.w(" = ");
                    self.ty(a, sy, src, ty);
                }
                self.w(";");
            }
            ItemKind::Const(t, v) => {
                self.w("const ");
                self.name(sy, name);
                self.w(": ");
                self.ty(a, sy, src, t);
                if let Some(b) = v {
                    self.w(" = ");
                    self.body(a, sy, src, b);
                }
                self.w(";");
            }
            ItemKind::Static(m, t, v) => {
                self.w("static ");
                self.mutbl(m);
                self.name(sy, name);
                self.w(": ");
                self.ty(a, sy, src, t);
                if let Some(b) = v {
                    self.w(" = ");
                    self.body(a, sy, src, b);
                }
                self.w(";");
            }
            ItemKind::Mod(items) => {
                self.w("mod ");
                self.name(sy, name);
                match items {
                    None => self.w(";"),
                    Some(l) => self.item_block(a, sy, src, it.attrs, inner, l),
                }
            }
            ItemKind::Use(u) => {
                self.w("use ");
                self.use_tree(a, sy, u);
                self.w(";");
            }
            ItemKind::ExternCrate(r) => {
                self.w("extern crate ");
                self.name(sy, name);
                if let Some(r) = r {
                    self.w(" as ");
                    self.name(sy, r);
                }
                self.w(";");
            }
            ItemKind::ForeignMod(abi, items) => {
                match abi {
                    Some(s) => {
                        self.w("extern \"");
                        self.w(sy.str(s));
                        self.w("\"");
                    }
                    None => self.w("extern"),
                }
                self.item_block(a, sy, src, it.attrs, inner, items);
            }
            ItemKind::Macro(m) => {
                let mc = a[m];
                self.path(a, sy, src, mc.path);
                self.w("!");
                if let Some(n) = it.name {
                    self.w(" ");
                    self.name(sy, n);
                    self.w(" ");
                }
                self.delimited(a, src, mc.delim, mc.tokens);
                if mc.delim != Delim::Brace {
                    self.w(";");
                }
            }
            ItemKind::Err => self.w("/* error */"),
        }
    }

    fn attrs_inline(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<Attr>) {
        for at in a.list(l) {
            self.attr(a, sy, src, at);
            if at.kind == AttrKind::Doc {
                self.nl();
            } else {
                self.w(" ");
            }
        }
    }

    fn item_block(&mut self, a: &Ast, sy: &Interner, src: &[u8], attrs: List<Attr>, inner: bool, items: List<ItemId>) {
        self.w(" {");
        self.ind += 1;
        if inner {
            for at in a.list(attrs) {
                if at.inner {
                    self.nl();
                    self.attr(a, sy, src, at);
                }
            }
        }
        for &i in a.list(items) {
            self.nl();
            self.item(a, sy, src, i);
        }
        self.ind -= 1;
        self.nl();
        self.w("}");
    }

    fn variant_data(&mut self, a: &Ast, sy: &Interner, src: &[u8], d: VariantData) {
        match d {
            VariantData::Unit => {}
            VariantData::Tuple(l) => {
                self.w("(");
                let mut first = true;
                for f in a.list(l) {
                    if !first {
                        self.w(", ");
                    }
                    first = false;
                    self.attrs_inline(a, sy, src, f.attrs);
                    self.vis(a, sy, src, f.vis);
                    self.ty(a, sy, src, f.ty);
                }
                self.w(")");
            }
            VariantData::Named(l) => {
                self.w("{");
                self.ind += 1;
                for f in a.list(l) {
                    self.nl();
                    self.attrs_inline(a, sy, src, f.attrs);
                    self.vis(a, sy, src, f.vis);
                    self.name(sy, f.name.unwrap_or(sym::UNDERSCORE));
                    self.w(": ");
                    self.ty(a, sy, src, f.ty);
                    self.w(",");
                }
                self.ind -= 1;
                self.nl();
                self.w("}");
            }
        }
    }

    fn use_tree(&mut self, a: &Ast, sy: &Interner, u: UseTreeId) {
        let t = a[u];
        let p = a[t.prefix];
        if p.global {
            self.w("::");
        }
        let segs = a.list(p.segs);
        for (i, s) in segs.iter().enumerate() {
            if i > 0 {
                self.w("::");
            }
            self.name(sy, s.name);
        }
        let sep = if segs.is_empty() { "" } else { "::" };
        match t.kind {
            UseKind::Simple(None) => {}
            UseKind::Simple(Some(r)) => {
                self.w(" as ");
                self.name(sy, r);
            }
            UseKind::Glob => {
                self.w(sep);
                self.w("*");
            }
            UseKind::Nested(l) => {
                self.w(sep);
                self.w("{");
                let mut first = true;
                for &x in a.list(l) {
                    if !first {
                        self.w(", ");
                    }
                    first = false;
                    self.use_tree(a, sy, x);
                }
                self.w("}");
            }
        }
    }

    // ------------------------------------------------------------ statements and blocks

    fn block(&mut self, a: &Ast, sy: &Interner, src: &[u8], b: BlockId) {
        let b = a[b];
        match b.kind {
            BlockKind::Normal => {}
            BlockKind::Unsafe => self.w("unsafe "),
            BlockKind::Const => self.w("const "),
            BlockKind::Async => self.w("async "),
        }
        self.w("{");
        self.ind += 1;
        for at in a.list(b.attrs) {
            self.nl();
            self.attr(a, sy, src, at);
        }
        for &s in a.list(b.stmts) {
            self.nl();
            self.stmt(a, sy, src, s);
        }
        if let Some(t) = b.tail {
            self.nl();
            self.expr(a, sy, src, t);
        }
        self.ind -= 1;
        self.nl();
        self.w("}");
    }

    fn stmt(&mut self, a: &Ast, sy: &Interner, src: &[u8], s: StmtId) {
        let s = a[s];
        if !matches!(s.kind, StmtKind::Item(_)) {
            self.attrs(a, sy, src, s.attrs);
        }
        match s.kind {
            StmtKind::Let(p, t, init, els) => {
                self.w("let ");
                self.pat(a, sy, src, p);
                if let Some(t) = t {
                    self.w(": ");
                    self.ty(a, sy, src, t);
                }
                if let Some(e) = init {
                    self.w(" = ");
                    self.expr(a, sy, src, e);
                }
                if let Some(b) = els {
                    self.w(" else ");
                    self.block(a, sy, src, b);
                }
                self.w(";");
            }
            StmtKind::Item(i) => self.item(a, sy, src, i),
            StmtKind::Expr(e) => self.expr(a, sy, src, e),
            StmtKind::Semi(e) => {
                self.expr(a, sy, src, e);
                self.w(";");
            }
            StmtKind::Empty => self.w(";"),
            StmtKind::Err => self.w("/* error */;"),
        }
    }

    // ------------------------------------------------------------ expressions

    fn expr_list(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<ExprId>) {
        let mut first = true;
        for &e in a.list(l) {
            if !first {
                self.w(", ");
            }
            first = false;
            self.expr(a, sy, src, e);
        }
    }

    fn label(&mut self, sy: &Interner, l: Option<Sym>) {
        if let Some(l) = l {
            self.w(sy.str(l));
            self.w(": ");
        }
    }

    pub fn expr(&mut self, a: &Ast, sy: &Interner, src: &[u8], e: ExprId) {
        for &(at, l) in a.expr_attrs.iter() {
            if at == e {
                self.attrs_inline(a, sy, src, l);
            }
        }
        let x = a[e];
        match x.kind {
            ExprKind::Lit(_) => self.w(text(src, x.sp)),
            ExprKind::Path(p) => self.path(a, sy, src, p),
            ExprKind::Unary(op, inner) => {
                self.w(match op {
                    UnOp::Neg => "-",
                    UnOp::Not => "!",
                    UnOp::Deref => "*",
                });
                self.expr(a, sy, src, inner);
            }
            ExprKind::Ref(m, inner) => {
                self.w("&");
                self.mutbl(m);
                self.expr(a, sy, src, inner);
            }
            ExprKind::RawRef(m, inner) => {
                self.w(if m == Mutability::Mut { "&raw mut " } else { "&raw const " });
                self.expr(a, sy, src, inner);
            }
            ExprKind::Binary(op, l, r) => {
                self.expr(a, sy, src, l);
                self.w(" ");
                self.w(binop(op));
                self.w(" ");
                self.expr(a, sy, src, r);
            }
            ExprKind::Assign(l, r) => {
                self.expr(a, sy, src, l);
                self.w(" = ");
                self.expr(a, sy, src, r);
            }
            ExprKind::AssignOp(op, l, r) => {
                self.expr(a, sy, src, l);
                self.w(" ");
                self.w(binop(op));
                self.w("= ");
                self.expr(a, sy, src, r);
            }
            ExprKind::Cast(inner, t) => {
                self.expr(a, sy, src, inner);
                self.w(" as ");
                self.ty(a, sy, src, t);
            }
            ExprKind::Call(f, args) => {
                self.expr(a, sy, src, f);
                self.w("(");
                self.expr_list(a, sy, src, args);
                self.w(")");
            }
            ExprKind::MethodCall(m) => {
                let mc = a[m];
                self.expr(a, sy, src, mc.recv);
                self.w(".");
                self.name(sy, mc.name);
                if let Some(g) = mc.args_generic {
                    self.generic_args(a, sy, src, g, true);
                }
                self.w("(");
                self.expr_list(a, sy, src, mc.args);
                self.w(")");
            }
            ExprKind::Field(inner, m) => {
                self.expr(a, sy, src, inner);
                self.w(".");
                self.member(sy, m);
            }
            ExprKind::Index(l, r) => {
                self.expr(a, sy, src, l);
                self.w("[");
                self.expr(a, sy, src, r);
                self.w("]");
            }
            ExprKind::Try(inner) => {
                self.expr(a, sy, src, inner);
                self.w("?");
            }
            ExprKind::Await(inner) => {
                self.expr(a, sy, src, inner);
                self.w(".await");
            }
            ExprKind::Range(l, r, lim) => {
                if let Some(l) = l {
                    self.expr(a, sy, src, l);
                }
                self.w(if lim == RangeLimits::Closed { "..=" } else { ".." });
                if let Some(r) = r {
                    self.expr(a, sy, src, r);
                }
            }
            ExprKind::Block(b, l) => {
                self.label(sy, l);
                self.block(a, sy, src, b);
            }
            ExprKind::If(..) => {
                let mut cur = e;
                loop {
                    match a[cur].kind {
                        ExprKind::If(c, t, els) => {
                            self.w("if ");
                            self.expr(a, sy, src, c);
                            self.w(" ");
                            self.block(a, sy, src, t);
                            match els {
                                Some(n) => {
                                    self.w(" else ");
                                    cur = n;
                                }
                                None => break,
                            }
                        }
                        _ => {
                            self.expr(a, sy, src, cur);
                            break;
                        }
                    }
                }
            }
            ExprKind::Let(p, inner) => {
                self.w("let ");
                self.pat(a, sy, src, p);
                self.w(" = ");
                self.expr(a, sy, src, inner);
            }
            ExprKind::Match(s, arms) => {
                self.w("match ");
                self.expr(a, sy, src, s);
                self.w(" {");
                self.ind += 1;
                for arm in a.list(arms) {
                    self.nl();
                    self.attrs_inline(a, sy, src, arm.attrs);
                    self.pat(a, sy, src, arm.pat);
                    if let Some(g) = arm.guard {
                        self.w(" if ");
                        self.expr(a, sy, src, g);
                    }
                    self.w(" => ");
                    self.expr(a, sy, src, arm.body);
                    self.w(",");
                }
                self.ind -= 1;
                self.nl();
                self.w("}");
            }
            ExprKind::While(c, b, l) => {
                self.label(sy, l);
                self.w("while ");
                self.expr(a, sy, src, c);
                self.w(" ");
                self.block(a, sy, src, b);
            }
            ExprKind::Loop(b, l) => {
                self.label(sy, l);
                self.w("loop ");
                self.block(a, sy, src, b);
            }
            ExprKind::For(p, it, b, l) => {
                self.label(sy, l);
                self.w("for ");
                self.pat(a, sy, src, p);
                self.w(" in ");
                self.expr(a, sy, src, it);
                self.w(" ");
                self.block(a, sy, src, b);
            }
            ExprKind::Break(l, v) => {
                self.w("break");
                if let Some(l) = l {
                    self.w(" ");
                    self.w(sy.str(l));
                }
                if let Some(v) = v {
                    self.w(" ");
                    self.expr(a, sy, src, v);
                }
            }
            ExprKind::Continue(l) => {
                self.w("continue");
                if let Some(l) = l {
                    self.w(" ");
                    self.w(sy.str(l));
                }
            }
            ExprKind::Return(v) => {
                self.w("return");
                if let Some(v) = v {
                    self.w(" ");
                    self.expr(a, sy, src, v);
                }
            }
            ExprKind::Closure(c) => {
                let c = a[c];
                if c.is_move {
                    self.w("move ");
                }
                self.w("|");
                let mut first = true;
                for p in a.list(c.params) {
                    if !first {
                        self.w(", ");
                    }
                    first = false;
                    self.pat(a, sy, src, p.pat);
                    if let Some(t) = p.ty {
                        self.w(": ");
                        self.ty(a, sy, src, t);
                    }
                }
                self.w("| ");
                if let Some(r) = c.ret {
                    self.w("-> ");
                    self.ty(a, sy, src, r);
                    self.w(" ");
                }
                self.expr(a, sy, src, c.body);
            }
            ExprKind::Tuple(l) => {
                self.w("(");
                self.expr_list(a, sy, src, l);
                if l.len == 1 {
                    self.w(",");
                }
                self.w(")");
            }
            ExprKind::Array(l) => {
                self.w("[");
                self.expr_list(a, sy, src, l);
                self.w("]");
            }
            ExprKind::Repeat(v, n) => {
                self.w("[");
                self.expr(a, sy, src, v);
                self.w("; ");
                self.expr(a, sy, src, n);
                self.w("]");
            }
            ExprKind::Struct(p, fields, base) => {
                self.path(a, sy, src, p);
                self.w(" {");
                let mut first = true;
                for f in a.list(fields) {
                    self.w(if first { " " } else { ", " });
                    first = false;
                    self.attrs_inline(a, sy, src, f.attrs);
                    self.member(sy, f.name);
                    if !f.shorthand {
                        self.w(": ");
                        self.expr(a, sy, src, f.expr);
                    }
                }
                if let Some(b) = base {
                    self.w(if first { " .." } else { ", .." });
                    self.expr(a, sy, src, b);
                }
                self.w(" }");
            }
            ExprKind::Paren(inner) => {
                self.w("(");
                self.expr(a, sy, src, inner);
                self.w(")");
            }
            ExprKind::Macro(m) => self.mac(a, sy, src, m),
            ExprKind::Err => self.w("/* error */"),
        }
    }

    fn member(&mut self, sy: &Interner, m: Member) {
        match m {
            Member::Named(n) => self.name(sy, n),
            Member::Index(i) => push_u32(&mut self.out, i),
        }
    }

    // ------------------------------------------------------------ patterns

    fn pat_list(&mut self, a: &Ast, sy: &Interner, src: &[u8], l: List<PatId>) {
        let mut first = true;
        for &p in a.list(l) {
            if !first {
                self.w(", ");
            }
            first = false;
            self.pat(a, sy, src, p);
        }
    }

    pub fn pat(&mut self, a: &Ast, sy: &Interner, src: &[u8], p: PatId) {
        match a[p].kind {
            PatKind::Wild => self.w("_"),
            PatKind::Rest => self.w(".."),
            PatKind::Ident { by_ref, mutbl, name, sub } => {
                if by_ref {
                    self.w("ref ");
                }
                self.mutbl(mutbl);
                self.name(sy, name);
                if let Some(s) = sub {
                    self.w(" @ ");
                    self.pat(a, sy, src, s);
                }
            }
            PatKind::Lit(e) => self.expr(a, sy, src, e),
            PatKind::Range(l, r, lim) => {
                if let Some(l) = l {
                    self.expr(a, sy, src, l);
                }
                self.w(if lim == RangeLimits::Closed { "..=" } else { ".." });
                if let Some(r) = r {
                    self.expr(a, sy, src, r);
                }
            }
            PatKind::Path(path) => self.path(a, sy, src, path),
            PatKind::TupleStruct(path, l) => {
                self.path(a, sy, src, path);
                self.w("(");
                self.pat_list(a, sy, src, l);
                self.w(")");
            }
            PatKind::Struct(path, fields, rest) => {
                self.path(a, sy, src, path);
                self.w(" {");
                let mut first = true;
                for f in a.list(fields) {
                    self.w(if first { " " } else { ", " });
                    first = false;
                    if f.shorthand {
                        self.pat(a, sy, src, f.pat);
                    } else {
                        self.member(sy, f.name);
                        self.w(": ");
                        self.pat(a, sy, src, f.pat);
                    }
                }
                if rest {
                    self.w(if first { " .." } else { ", .." });
                }
                self.w(" }");
            }
            PatKind::Tuple(l) => {
                self.w("(");
                self.pat_list(a, sy, src, l);
                if l.len == 1 && !matches!(a[a.list(l)[0]].kind, PatKind::Rest) {
                    self.w(",");
                }
                self.w(")");
            }
            PatKind::Slice(l) => {
                self.w("[");
                self.pat_list(a, sy, src, l);
                self.w("]");
            }
            PatKind::Ref(m, inner) => {
                self.w("&");
                self.mutbl(m);
                self.pat(a, sy, src, inner);
            }
            PatKind::Or(l) => {
                let mut first = true;
                for &x in a.list(l) {
                    if !first {
                        self.w(" | ");
                    }
                    first = false;
                    self.pat(a, sy, src, x);
                }
            }
            PatKind::Paren(inner) => {
                self.w("(");
                self.pat(a, sy, src, inner);
                self.w(")");
            }
            PatKind::Macro(m) => self.mac(a, sy, src, m),
            PatKind::Err => self.w("_"),
        }
    }
}
