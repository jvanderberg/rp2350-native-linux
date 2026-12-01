//! Items. Function bodies and const/static initializers are never parsed
//! here: they are stepped over and kept as [`Body::Lazy`] spans
//! ("items first, bodies later", plan 3.1).

use super::ast::*;
use super::intern::sym;
use super::parse::{sp_of, Fail, PResult, Parser};
use super::token::T;

impl Parser {
    fn ident_is(&self, t: super::token::Token, s: &[u8]) -> bool {
        t.kind == T::Ident && !t.raw && self.text(t) == s
    }

    /// Whether an item starts here (statement position: `const {`,
    /// `unsafe {` and `async {` are expressions).
    pub(super) fn is_item_start(&mut self) -> bool {
        let t = self.cur();
        match t.kind {
            T::Fn | T::Struct | T::Enum | T::Trait | T::Impl | T::Type | T::Use | T::Mod | T::Extern | T::Pub => true,
            T::Static => !matches!(self.peek_kind(1), T::Or | T::OrOr | T::Move),
            T::Const => !matches!(self.peek_kind(1), T::OpenBrace | T::Or | T::OrOr | T::Move),
            T::Unsafe => {
                let n = self.peek(1);
                matches!(n.kind, T::Fn | T::Impl | T::Trait | T::Extern | T::Mod) || self.ident_is(n, b"auto")
            }
            T::Async => {
                let n = self.peek_kind(1);
                n == T::Fn || (n == T::Unsafe && self.peek_kind(2) == T::Fn)
            }
            T::Ident => {
                let n = self.peek(1);
                if self.ident_is(t, b"union") {
                    n.kind == T::Ident
                } else if self.ident_is(t, b"auto") {
                    n.kind == T::Trait
                } else if self.ident_is(t, b"macro_rules") {
                    n.kind == T::Not && self.peek_kind(2) == T::Ident
                } else if self.ident_is(t, b"safe") {
                    matches!(n.kind, T::Fn | T::Static)
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Items up to (not including) `close` (`}` or end of file), with
    /// recovery at each item.
    pub(super) fn items_until(&mut self, close: T) -> List<ItemId> {
        let m = self.mark::<ItemId>();
        loop {
            if self.is(close) || self.is(T::Eof) {
                break;
            }
            let lo = self.lo();
            let level = self.braces;
            let start = self.ntok;
            let save = self.save();
            let r = match self.outer_attrs() {
                Ok(attrs) => self.item(attrs, lo),
                Err(f) => Err(f),
            };
            match r {
                Ok(id) => {
                    self.unsave(save);
                    if self.cfg_on(self.ast[id].attrs) {
                        self.spush(id);
                    }
                }
                Err(_) => {
                    self.restore(save);
                    self.recover_item(level, close == T::Eof, start);
                    let sp = self.sp_from(lo);
                    let id = self.ast.push(Item {
                        kind: ItemKind::Err,
                        name: None,
                        vis: Vis::Inherited,
                        attrs: List::EMPTY,
                        file: self.file,
                        sp,
                    });
                    self.spush(id);
                }
            }
        }
        self.finish(m)
    }

    /// Whether attributes `attrs` keep their item or statement: each
    /// `#[cfg(..)]` holds (G83), as rustc's cfg-stripping before name
    /// resolution, for the board's target (linux, arm, 32-bit, little
    /// endian, unix, debug_assertions); `test`, a `feature` and the rest
    /// don't.
    pub(super) fn cfg_on(&self, attrs: List<Attr>) -> bool {
        !self.strip_cfg || self.ast.list(attrs).iter().all(|a| match a.kind {
            AttrKind::Normal { path, meta: Some(m), .. } if self.path_word(path) == Some(b"cfg") => self.cfg_list(m).unwrap_or(true),
            _ => true,
        })
    }

    /// G168: the value of `cfg!(pred)`, with the board's cfg as
    /// `cfg_on`'s; None when cfg isn't stripped (the macro then stays,
    /// and sema says it's unsupported) or its tokens aren't one predicate.
    pub(super) fn cfg_macro(&mut self, path: PathId, m: MacroId) -> Option<bool> {
        let mc = self.ast[m];
        if !self.strip_cfg || mc.delim != Delim::Paren || self.path_word(path) != Some(b"cfg") {
            return None;
        }
        let meta = self.meta_from_tokens(path, mc.tokens)?;
        self.cfg_list(meta)
    }

    /// `cfg(pred)`'s value; None if it isn't one predicate.
    fn cfg_list(&self, m: MetaId) -> Option<bool> {
        match self.ast[m] {
            Meta::List(_, l) if l.len == 1 => Some(self.cfg_pred(self.ast.list(l)[0])),
            _ => None,
        }
    }

    fn cfg_pred(&self, m: MetaId) -> bool {
        match self.ast[m] {
            Meta::Word(p) => matches!(self.path_word(p), Some(b"unix" | b"debug_assertions")),
            Meta::NameValue(p, v) => {
                let sp = self.ast[v].sp;
                let t = self.lx.text(sp.lo, sp.hi);
                let want: &[u8] = match self.path_word(p) {
                    Some(b"target_os") => b"\"linux\"",
                    Some(b"target_arch") => b"\"arm\"",
                    Some(b"target_pointer_width") => b"\"32\"",
                    Some(b"target_endian") => b"\"little\"",
                    Some(b"target_family") => b"\"unix\"",
                    _ => return false,
                };
                t == want
            }
            Meta::List(p, l) => {
                let xs = self.ast.list(l);
                match self.path_word(p) {
                    Some(b"not") => xs.len() == 1 && !self.cfg_pred(xs[0]),
                    Some(b"all") => xs.iter().all(|&x| self.cfg_pred(x)),
                    Some(b"any") => xs.iter().any(|&x| self.cfg_pred(x)),
                    _ => false,
                }
            }
            Meta::Lit(_) => false,
        }
    }

    /// A one-segment path's name.
    fn path_word(&self, p: PathId) -> Option<&[u8]> {
        match self.ast.list(self.ast[p].segs) {
            [s] => Some(self.sy.get(s.name)),
            _ => None,
        }
    }

    /// An item after its outer attributes (`lo` is where they start).
    pub(super) fn item(&mut self, attrs: List<Attr>, lo: u32) -> PResult<ItemId> {
        self.enter()?;
        let r = self.item_inner(attrs, lo);
        self.leave();
        r
    }

    fn mk_item(&mut self, kind: ItemKind, name: Option<super::intern::Sym>, vis: Vis, attrs: List<Attr>, lo: u32) -> ItemId {
        let sp = self.sp_from(lo);
        self.ast.push(Item { kind, name, vis, attrs, file: self.file, sp })
    }

    fn item_inner(&mut self, attrs: List<Attr>, lo: u32) -> PResult<ItemId> {
        let vis = self.vis()?;
        let t = self.cur();
        let t1 = self.peek(1);
        let k1 = t1.kind;
        match t.kind {
            T::Use => {
                self.bump();
                let tree = self.use_tree()?;
                self.expect(T::Semi)?;
                Ok(self.mk_item(ItemKind::Use(tree), None, vis, attrs, lo))
            }
            T::Extern if k1 == T::Crate => {
                self.bump();
                self.bump();
                let name = if self.eat(T::SelfLower) { sym::SELF_LOWER } else { self.expect_ident()? };
                let rename = if self.eat(T::As) {
                    if self.eat(T::Underscore) {
                        Some(sym::UNDERSCORE)
                    } else {
                        Some(self.expect_ident()?)
                    }
                } else {
                    None
                };
                self.expect(T::Semi)?;
                Ok(self.mk_item(ItemKind::ExternCrate(rename), Some(name), vis, attrs, lo))
            }
            T::Extern
                if k1 == T::OpenBrace
                    || (matches!(k1, T::Str | T::RawStr) && self.peek_kind(2) == T::OpenBrace) =>
            {
                self.bump();
                let abi = if self.is(T::OpenBrace) { None } else { Some(self.abi()) };
                self.foreign_mod(abi, attrs, vis, lo)
            }
            T::Unsafe if k1 == T::Extern && self.is_unsafe_extern_block() => {
                self.bump();
                self.bump();
                let abi = if self.is(T::OpenBrace) { None } else { Some(self.abi()) };
                self.foreign_mod(abi, attrs, vis, lo)
            }
            T::Fn | T::Async | T::Extern => self.fn_item(attrs, vis, lo),
            T::Unsafe if matches!(k1, T::Fn | T::Extern) => self.fn_item(attrs, vis, lo),
            T::Const if matches!(k1, T::Fn | T::Unsafe | T::Extern | T::Async) => self.fn_item(attrs, vis, lo),
            T::Ident if self.ident_is(t, b"safe") && k1 == T::Fn => {
                self.bump();
                self.fn_item(attrs, vis, lo)
            }
            T::Const => {
                self.bump();
                let name = if self.eat(T::Underscore) { sym::UNDERSCORE } else { self.expect_ident()? };
                self.expect(T::Colon)?;
                let ty = self.ty()?;
                let value = self.lazy_init()?;
                self.expect(T::Semi)?;
                Ok(self.mk_item(ItemKind::Const(ty, value), Some(name), vis, attrs, lo))
            }
            T::Static => {
                self.bump();
                self.static_rest(attrs, vis, lo)
            }
            T::Ident if self.ident_is(t, b"safe") && k1 == T::Static => {
                self.bump();
                self.bump();
                self.static_rest(attrs, vis, lo)
            }
            T::Struct => {
                self.bump();
                self.struct_item(false, attrs, vis, lo)
            }
            T::Ident if self.ident_is(t, b"union") && k1 == T::Ident => {
                self.bump();
                self.struct_item(true, attrs, vis, lo)
            }
            T::Enum => self.enum_item(attrs, vis, lo),
            T::Trait => self.trait_item(attrs, vis, lo),
            T::Ident if self.ident_is(t, b"auto") && k1 == T::Trait => self.trait_item(attrs, vis, lo),
            T::Unsafe if k1 == T::Trait || self.ident_is(t1, b"auto") => self.trait_item(attrs, vis, lo),
            T::Impl => self.impl_item(attrs, vis, lo),
            T::Unsafe if k1 == T::Impl => self.impl_item(attrs, vis, lo),
            T::Type => self.type_alias(attrs, vis, lo),
            T::Mod => self.mod_item(attrs, vis, lo),
            T::Unsafe if k1 == T::Mod => {
                self.bump();
                self.mod_item(attrs, vis, lo)
            }
            T::Ident if self.ident_is(t, b"macro_rules") && k1 == T::Not => {
                let plo = self.lo();
                self.bump();
                let path = self.single_seg_path(sym::MACRO_RULES, sp_of(t));
                self.bump(); // !
                let name = self.expect_ident()?;
                let (delim, tokens) = self.token_tree()?;
                if delim != Delim::Brace {
                    self.expect(T::Semi)?;
                }
                let sp = self.sp_from(plo);
                let m = self.ast.push(MacCall { path, delim, tokens, args: MacArgs::Tokens, sp });
                Ok(self.mk_item(ItemKind::Macro(m), Some(name), vis, attrs, lo))
            }
            T::Ident | T::PathSep | T::SelfLower | T::Super | T::Crate if vis == Vis::Inherited => {
                let plo = self.lo();
                let path = self.path_mod()?;
                if !self.is(T::Not) {
                    return Err(self.expected("`!` (an item)"));
                }
                let m = self.mac_call(path, plo)?;
                if self.ast[m].delim != Delim::Brace {
                    self.expect(T::Semi)?;
                }
                Ok(self.mk_item(ItemKind::Macro(m), None, vis, attrs, lo))
            }
            _ => Err(self.expected("item")),
        }
    }

    /// `unsafe extern "abi" {` (2024), not `unsafe extern "C" fn`.
    fn is_unsafe_extern_block(&mut self) -> bool {
        let k2 = self.peek_kind(2);
        k2 == T::OpenBrace || (matches!(k2, T::Str | T::RawStr) && self.peek_kind(3) == T::OpenBrace)
    }

    fn foreign_mod(&mut self, abi: Option<super::intern::Sym>, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        self.expect(T::OpenBrace)?;
        let inner = self.inner_attrs()?;
        let attrs = self.concat_attrs(attrs, inner);
        let items = self.items_until(T::CloseBrace);
        self.expect(T::CloseBrace)?;
        Ok(self.mk_item(ItemKind::ForeignMod(abi, items), None, vis, attrs, lo))
    }

    /// The outer attributes followed by the inner ones, as one list.
    fn concat_attrs(&mut self, a: List<Attr>, b: List<Attr>) -> List<Attr> {
        if b.is_empty() {
            return a;
        }
        if a.is_empty() || a.start + a.len == b.start {
            return List::new(if a.is_empty() { b.start as usize } else { a.start as usize }, a.len() + b.len());
        }
        let start = self.ast.attrs.len();
        for i in 0..a.len() {
            let x = self.ast.attrs[a.start as usize + i];
            self.ast.attrs.push(x);
        }
        for i in 0..b.len() {
            let x = self.ast.attrs[b.start as usize + i];
            self.ast.attrs.push(x);
        }
        List::new(start, a.len() + b.len())
    }

    /// `pub`, `pub(crate)`, `pub(super)`, `pub(self)`, `pub(in path)`
    pub(super) fn vis(&mut self) -> PResult<Vis> {
        if !self.eat(T::Pub) {
            return Ok(Vis::Inherited);
        }
        if !self.is(T::OpenParen) {
            return Ok(Vis::Pub);
        }
        let k1 = self.peek_kind(1);
        let k2 = self.peek_kind(2);
        let v = match k1 {
            T::Crate if k2 == T::CloseParen => Vis::Crate,
            T::Super if k2 == T::CloseParen => Vis::Super,
            T::SelfLower if k2 == T::CloseParen => Vis::SelfMod,
            T::In => {
                self.bump();
                self.bump();
                let p = self.path_mod()?;
                self.expect(T::CloseParen)?;
                return Ok(Vis::In(p));
            }
            _ => return Ok(Vis::Pub),
        };
        self.bump();
        self.bump();
        self.bump();
        Ok(v)
    }

    /// `= expr` of a const or static: stepped over, kept as a lazy body.
    fn lazy_init(&mut self) -> PResult<Option<BodyId>> {
        if !self.eat(T::Eq) {
            return Ok(None);
        }
        if self.is(T::Semi) {
            return Err(self.expected("expression"));
        }
        let sp = self.skip_to_semi();
        Ok(Some(self.ast.push(Body::Lazy(sp))))
    }

    fn static_rest(&mut self, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        let m = if self.eat(T::Mut) { Mutability::Mut } else { Mutability::Not };
        let name = self.expect_ident()?;
        self.expect(T::Colon)?;
        let ty = self.ty()?;
        let value = self.lazy_init()?;
        self.expect(T::Semi)?;
        Ok(self.mk_item(ItemKind::Static(m, ty, value), Some(name), vis, attrs, lo))
    }

    fn fn_item(&mut self, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        let is_const = self.eat(T::Const);
        let is_async = self.eat(T::Async);
        let is_unsafe = self.eat(T::Unsafe);
        let abi = if self.eat(T::Extern) { Some(self.abi()) } else { None };
        self.expect(T::Fn)?;
        let name = self.expect_ident()?;
        let params_g = self.opt_generic_params()?;
        self.expect(T::OpenParen)?;
        let m = self.mark::<Param>();
        let mut self_param = None;
        let mut variadic = false;
        let mut first = true;
        while !self.is(T::CloseParen) {
            let pattrs = self.outer_attrs()?;
            if self.eat(T::DotDotDot) {
                variadic = true;
                self.eat(T::Comma);
                break;
            }
            if first {
                if let Some(sp) = self.self_param()? {
                    self_param = Some(sp);
                    first = false;
                    if !self.eat(T::Comma) {
                        break;
                    }
                    continue;
                }
            }
            first = false;
            let pat = self.pat()?;
            self.expect(T::Colon)?;
            if self.eat(T::DotDotDot) {
                variadic = true;
                self.eat(T::Comma);
                break;
            }
            let ty = self.ty()?;
            self.spush(Param { attrs: pattrs, pat, ty });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::CloseParen)?;
        let params = self.finish(m);
        let ret = if self.eat(T::RArrow) { Some(self.ty()?) } else { None };
        let preds = self.where_clause()?;
        let body = if self.eat(T::Semi) {
            None
        } else if self.is(T::OpenBrace) {
            let sp = self.skip_block();
            Some(self.ast.push(Body::Lazy(sp)))
        } else {
            return Err(self.expected("`{` or `;`"));
        };
        let generics = self.generics_id(params_g, preds);
        let f = self.ast.push(FnDecl {
            quals: FnQuals { is_const, is_async, is_unsafe, abi },
            generics,
            self_param,
            params,
            variadic,
            ret,
            body,
        });
        Ok(self.mk_item(ItemKind::Fn(f), Some(name), vis, attrs, lo))
    }

    /// `self`, `mut self`, `&self`, `&'a mut self`, `self: Ty`, if one is
    /// here.
    fn self_param(&mut self) -> PResult<Option<SelfParam>> {
        let lo = self.lo();
        let k0 = self.kind();
        let k1 = self.peek_kind(1);
        let kind = match k0 {
            T::And => {
                let k2 = self.peek_kind(2);
                let k3 = self.peek_kind(3);
                if k1 == T::SelfLower && k2 != T::PathSep {
                    self.bump();
                    self.bump();
                    SelfKind::Ref(None, Mutability::Not)
                } else if k1 == T::Mut && k2 == T::SelfLower && k3 != T::PathSep {
                    self.bump();
                    self.bump();
                    self.bump();
                    SelfKind::Ref(None, Mutability::Mut)
                } else if k1 == T::Lifetime && k2 == T::SelfLower && k3 != T::PathSep {
                    self.bump();
                    let l = self.bump();
                    self.bump();
                    SelfKind::Ref(Some(self.ident_sym(l)), Mutability::Not)
                } else if k1 == T::Lifetime && k2 == T::Mut && k3 == T::SelfLower {
                    self.bump();
                    let l = self.bump();
                    self.bump();
                    self.bump();
                    SelfKind::Ref(Some(self.ident_sym(l)), Mutability::Mut)
                } else {
                    return Ok(None);
                }
            }
            T::SelfLower if k1 != T::PathSep => {
                self.bump();
                if self.eat(T::Colon) {
                    SelfKind::Explicit(self.ty()?)
                } else {
                    SelfKind::Value
                }
            }
            T::Mut if k1 == T::SelfLower => {
                self.bump();
                self.bump();
                let kind = if self.eat(T::Colon) { SelfKind::Explicit(self.ty()?) } else { SelfKind::Value };
                return Ok(Some(SelfParam { kind, mutbl: Mutability::Mut, sp: self.sp_from(lo) }));
            }
            _ => return Ok(None),
        };
        Ok(Some(SelfParam { kind, mutbl: Mutability::Not, sp: self.sp_from(lo) }))
    }

    fn struct_item(&mut self, is_union: bool, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        let name = self.expect_ident()?;
        let params = self.opt_generic_params()?;
        let mut preds = self.where_clause()?;
        let data = match self.kind() {
            T::OpenBrace => VariantData::Named(self.named_fields()?),
            T::OpenParen if preds.is_empty() => {
                let f = self.tuple_fields()?;
                preds = self.where_clause()?;
                self.expect(T::Semi)?;
                VariantData::Tuple(f)
            }
            T::Semi => {
                self.bump();
                VariantData::Unit
            }
            _ => return Err(self.expected("`{`, `(` or `;`")),
        };
        let g = self.generics_id(params, preds);
        let kind = if is_union { ItemKind::Union(g, data) } else { ItemKind::Struct(g, data) };
        Ok(self.mk_item(kind, Some(name), vis, attrs, lo))
    }

    fn named_fields(&mut self) -> PResult<List<FieldDef>> {
        self.expect(T::OpenBrace)?;
        let m = self.mark::<FieldDef>();
        while !self.is(T::CloseBrace) {
            let lo = self.lo();
            let attrs = self.outer_attrs()?;
            let vis = self.vis()?;
            let name = self.expect_ident()?;
            self.expect(T::Colon)?;
            let ty = self.ty()?;
            let sp = self.sp_from(lo);
            self.spush(FieldDef { attrs, vis, name: Some(name), ty, sp });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::CloseBrace)?;
        Ok(self.finish(m))
    }

    fn tuple_fields(&mut self) -> PResult<List<FieldDef>> {
        self.expect(T::OpenParen)?;
        let m = self.mark::<FieldDef>();
        while !self.is(T::CloseParen) {
            let lo = self.lo();
            let attrs = self.outer_attrs()?;
            let vis = self.vis()?;
            let ty = self.ty()?;
            let sp = self.sp_from(lo);
            self.spush(FieldDef { attrs, vis, name: None, ty, sp });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::CloseParen)?;
        Ok(self.finish(m))
    }

    fn enum_item(&mut self, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        self.bump();
        let name = self.expect_ident()?;
        let params = self.opt_generic_params()?;
        let preds = self.where_clause()?;
        self.expect(T::OpenBrace)?;
        let m = self.mark::<Variant>();
        while !self.is(T::CloseBrace) {
            let vlo = self.lo();
            let vattrs = self.outer_attrs()?;
            self.vis()?;
            let vname = self.expect_ident()?;
            let data = match self.kind() {
                T::OpenBrace => VariantData::Named(self.named_fields()?),
                T::OpenParen => VariantData::Tuple(self.tuple_fields()?),
                _ => VariantData::Unit,
            };
            let disc = if self.eat(T::Eq) { Some(self.expr()?) } else { None };
            let sp = self.sp_from(vlo);
            self.spush(Variant { attrs: vattrs, name: vname, data, disc, sp });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::CloseBrace)?;
        let variants = self.finish(m);
        let g = self.generics_id(params, preds);
        Ok(self.mk_item(ItemKind::Enum(g, variants), Some(name), vis, attrs, lo))
    }

    fn trait_item(&mut self, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        let is_unsafe = self.eat(T::Unsafe);
        let mut is_auto = false;
        if self.is(T::Ident) {
            self.bump(); // auto
            is_auto = true;
        }
        self.expect(T::Trait)?;
        let name = self.expect_ident()?;
        let params = self.opt_generic_params()?;
        let supertraits = if self.eat(T::Colon) { self.bounds(true)? } else { List::EMPTY };
        let preds = self.where_clause()?;
        self.expect(T::OpenBrace)?;
        let inner = self.inner_attrs()?;
        let attrs = self.concat_attrs(attrs, inner);
        let items = self.items_until(T::CloseBrace);
        self.expect(T::CloseBrace)?;
        let generics = self.generics_id(params, preds);
        let tr = self.ast.push(Trait { is_unsafe, is_auto, generics, supertraits, items });
        Ok(self.mk_item(ItemKind::Trait(tr), Some(name), vis, attrs, lo))
    }

    fn impl_item(&mut self, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        let is_unsafe = self.eat(T::Unsafe);
        self.expect(T::Impl)?;
        let params = if self.is(T::Lt) && self.impl_has_generics() { self.generic_params()? } else { List::EMPTY };
        // `impl const Trait for X`: accepted, not kept
        if self.is(T::Const) {
            self.bump();
        }
        let negative = self.eat(T::Not);
        let first = self.ty()?;
        let (trait_ref, self_ty) = if self.eat(T::For) {
            let p = match self.ast[first].kind {
                TyKind::Path(p) => p,
                _ => {
                    let sp = self.ast[first].sp;
                    self.error(sp, "expected a trait, found a type");
                    return Err(Fail);
                }
            };
            (Some(p), self.ty()?)
        } else {
            if negative {
                let sp = self.tok_sp();
                self.error(sp, "inherent impls cannot be negative");
                return Err(Fail);
            }
            (None, first)
        };
        let preds = self.where_clause()?;
        self.expect(T::OpenBrace)?;
        let inner = self.inner_attrs()?;
        let attrs = self.concat_attrs(attrs, inner);
        let items = self.items_until(T::CloseBrace);
        self.expect(T::CloseBrace)?;
        let generics = self.generics_id(params, preds);
        let im = self.ast.push(Impl {
            is_unsafe,
            negative,
            generics,
            trait_ref,
            self_ty,
            items,
        });
        Ok(self.mk_item(ItemKind::Impl(im), None, vis, attrs, lo))
    }

    /// After `impl`, at `<`: generic parameters (`impl<T>`), not a
    /// qualified path type (`impl <T as X>::Y`).
    fn impl_has_generics(&mut self) -> bool {
        match self.peek_kind(1) {
            T::Gt | T::Lifetime | T::Const | T::Pound => true,
            T::Ident => matches!(self.peek_kind(2), T::Gt | T::Comma | T::Colon | T::Eq),
            _ => false,
        }
    }

    fn type_alias(&mut self, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        self.bump();
        let name = self.expect_ident()?;
        let params = self.opt_generic_params()?;
        let bounds = if self.eat(T::Colon) { self.bounds(true)? } else { List::EMPTY };
        let mut preds = self.where_clause()?;
        let ty = if self.eat(T::Eq) { Some(self.ty()?) } else { None };
        if preds.is_empty() {
            preds = self.where_clause()?;
        }
        self.expect(T::Semi)?;
        let generics = self.generics_id(params, preds);
        let a = self.ast.push(TyAlias { generics, bounds, ty });
        Ok(self.mk_item(ItemKind::TypeAlias(a), Some(name), vis, attrs, lo))
    }

    fn mod_item(&mut self, attrs: List<Attr>, vis: Vis, lo: u32) -> PResult<ItemId> {
        self.expect(T::Mod)?;
        let name = self.expect_ident()?;
        if self.eat(T::Semi) {
            return Ok(self.mk_item(ItemKind::Mod(None), Some(name), vis, attrs, lo));
        }
        self.expect(T::OpenBrace)?;
        let inner = self.inner_attrs()?;
        let attrs = self.concat_attrs(attrs, inner);
        let items = self.items_until(T::CloseBrace);
        self.expect(T::CloseBrace)?;
        Ok(self.mk_item(ItemKind::Mod(Some(items)), Some(name), vis, attrs, lo))
    }

    /// `a::b::{c, d as e, f::*}`
    pub(super) fn use_tree(&mut self) -> PResult<UseTreeId> {
        self.enter()?;
        let r = self.use_tree_inner();
        self.leave();
        r
    }

    fn use_tree_inner(&mut self) -> PResult<UseTreeId> {
        let lo = self.lo();
        let m = self.mark::<PathSeg>();
        let global = self.eat(T::PathSep);
        loop {
            let t = self.cur();
            let name = match t.kind {
                T::Ident => self.ident_sym(t),
                T::SelfLower => sym::SELF_LOWER,
                T::SelfUpper => sym::SELF_UPPER,
                T::Super => sym::SUPER,
                T::Crate => sym::CRATE,
                T::OpenBrace | T::Star => break,
                _ => return Err(self.expected("identifier, `{` or `*`")),
            };
            self.bump();
            self.spush(PathSeg { name, args: None, sp: sp_of(t) });
            if self.is(T::PathSep) {
                self.bump();
                continue;
            }
            break;
        }
        let segs = self.finish(m);
        let prefix = self.ast.push(Path { segs, qself: None, qpos: 0, global });
        let kind = if self.eat(T::Star) {
            UseKind::Glob
        } else if self.eat(T::OpenBrace) {
            let m = self.mark::<UseTreeId>();
            while !self.is(T::CloseBrace) {
                let u = self.use_tree()?;
                self.spush(u);
                if !self.eat(T::Comma) {
                    break;
                }
            }
            self.expect(T::CloseBrace)?;
            UseKind::Nested(self.finish(m))
        } else if self.eat(T::As) {
            if self.eat(T::Underscore) {
                UseKind::Simple(Some(sym::UNDERSCORE))
            } else {
                UseKind::Simple(Some(self.expect_ident()?))
            }
        } else {
            if segs.is_empty() {
                return Err(self.expected("path"));
            }
            UseKind::Simple(None)
        };
        let sp = self.sp_from(lo);
        Ok(self.ast.push(UseTree { prefix, kind, sp }))
    }
}
