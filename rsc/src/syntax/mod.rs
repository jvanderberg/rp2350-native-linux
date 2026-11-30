//! Lexer, AST and parser. Owner: the front-end workstream (rsc/README.md).
//!
//! Items first, bodies later (plan 3.1, 4.1):
//!
//! - [`parse_items`] parses a file into item headers. Every function body
//!   and const/static initializer is stepped over and kept as
//!   [`ast::Body::Lazy`], its byte span.
//! - [`parse_body`] parses one such span into an expression (a block for a
//!   function), into whatever arena it is given: a fresh per-body arena,
//!   or the file's own.
//! - [`parse_file`] is both: the headers, then every body (nested items'
//!   bodies included) into the same arena.
//!
//! The arena, the interner and the diagnostics belong to the caller and
//! are passed by `&mut`. The source is passed by value and handed back,
//! because the lexer owns its bytes (no struct in rsc borrows).

pub mod ast;
pub mod intern;
pub mod flt;
pub mod lexer;
pub mod lit;
pub mod print;
pub mod token;

mod expr;
mod item;
mod parse;
mod pat;
mod ty;

#[cfg(test)]
mod tests;

use alloc::vec::Vec;
use core::mem;

use ast::{Ast, Attr, Body, Expr, ExprId, ExprKind, ItemId, List, Sp};
use intern::Interner;
use lexer::Lexer;
use parse::Parser;
pub use parse::MAX_DEPTH;
use token::T;
pub use token::Edition;

use crate::diag::{Diag, FileId, Level, Span};

/// The items and inner attributes of one file.
#[derive(Clone, Copy, Debug)]
pub struct ParsedFile {
    pub file: FileId,
    pub items: List<ItemId>,
    pub attrs: List<Attr>,
}

fn take_parser(src: Vec<u8>, base: u32, file: FileId, ed: Edition, ast: &mut Ast, sy: &mut Interner) -> Parser {
    let lx = Lexer::new(src, base, file, ed);
    let mut p = Parser::new(lx, file, mem::take(ast), mem::replace(sy, Interner::empty()));
    p.strip_cfg = !p.ast.keep_cfg;
    p
}

fn give_back(p: Parser, ast: &mut Ast, sy: &mut Interner, diags: &mut Vec<Diag>) -> Vec<u8> {
    let (a, s, src, d) = p.into_parts();
    *ast = a;
    *sy = s;
    diags.extend(d);
    src
}

/// Pass 1: the item headers of a file, appended to `ast`. Bodies stay
/// lazy. Returns the file's items and the source bytes.
pub fn parse_items(
    src: Vec<u8>,
    file: FileId,
    ed: Edition,
    ast: &mut Ast,
    sy: &mut Interner,
    diags: &mut Vec<Diag>,
) -> (ParsedFile, Vec<u8>) {
    let mut p = take_parser(src, 0, file, ed, ast, sy);
    let attrs = match p.inner_attrs() {
        Ok(a) => a,
        Err(_) => {
            p.recover_item(0, true, 0);
            List::EMPTY
        }
    };
    let items = p.items_until(T::Eof);
    let src = give_back(p, ast, sy, diags);
    (ParsedFile { file, items, attrs }, src)
}

/// Pass 2: parses one lazy body (`span`, a byte range of `src`, the whole
/// file) into `ast`. Items inside it get lazy bodies of their own.
/// A fn parameter's pattern at `span` (G77: parsed with its body), into
/// `ast`.
pub fn parse_pat(src: &[u8], span: Sp, file: FileId, ed: Edition, ast: &mut Ast, sy: &mut Interner, diags: &mut Vec<Diag>) -> Option<crate::syntax::ast::PatId> {
    let (lo, hi) = (span.lo as usize, (span.hi as usize).min(src.len()));
    let mut p = take_parser(src[lo.min(hi)..hi].to_vec(), span.lo, file, ed, ast, sy);
    let r = p.pat().ok();
    give_back(p, ast, sy, diags);
    r
}

pub fn parse_body(
    src: &[u8],
    span: Sp,
    file: FileId,
    ed: Edition,
    ast: &mut Ast,
    sy: &mut Interner,
    diags: &mut Vec<Diag>,
) -> ExprId {
    let lo = span.lo as usize;
    let hi = (span.hi as usize).min(src.len());
    let bytes = src[lo.min(hi)..hi].to_vec();
    let mut p = take_parser(bytes, span.lo, file, ed, ast, sy);
    let e = match p.expr() {
        Ok(e) => {
            if !p.is(T::Eof) {
                p.expected("end of the body");
            }
            e
        }
        Err(_) => p.ast.push(Expr { kind: ExprKind::Err, sp: span }),
    };
    give_back(p, ast, sy, diags);
    e
}

/// Both passes over one file: the headers, then every lazy body in the
/// arena from `ast.bodies[first_body..]`, nested ones included.
pub fn parse_file(
    src: Vec<u8>,
    file: FileId,
    ed: Edition,
    ast: &mut Ast,
    sy: &mut Interner,
    diags: &mut Vec<Diag>,
) -> (ParsedFile, Vec<u8>) {
    let first_body = ast.bodies.len();
    let first_diag = diags.len();
    let keep = core::mem::replace(&mut ast.keep_cfg, true);
    let (pf, src) = parse_items(src, file, ed, ast, sy, diags);
    let mut i = first_body;
    while i < ast.bodies.len() {
        if let Body::Lazy(sp) = ast.bodies[i] {
            let e = parse_body(&src, sp, file, ed, ast, sy, diags);
            ast.bodies[i] = Body::Parsed(e);
        }
        i += 1;
    }
    ast.keep_cfg = keep;
    sort_diags(&mut diags[first_diag..]);
    (pf, src)
}

/// Sorts diagnostics by position, stably. An insertion sort: there are
/// few, they are nearly in order, and `sort_by_key` would bring driftsort
/// (4 KiB of stack and a lot of text).
pub fn sort_diags(d: &mut [Diag]) {
    for i in 1..d.len() {
        let mut j = i;
        while j > 0 && (d[j - 1].span.file, d[j - 1].span.lo) > (d[j].span.file, d[j].span.lo) {
            d.swap(j - 1, j);
            j -= 1;
        }
    }
}

/// Whether any diagnostic is an error.
pub fn has_errors(diags: &[Diag]) -> bool {
    diags.iter().any(|d| d.level == Level::Error)
}

/// A diagnostic span for an arena span.
pub fn span(file: FileId, sp: Sp) -> Span {
    sp.with_file(file)
}
